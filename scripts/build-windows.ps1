param(
    [ValidateSet("all", "models", "frontend", "core-test", "overlay-test", "tauri-build", "package-setup", "package-portable", "smoke-test")]
    [string]$Stage = "all"
)

$ErrorActionPreference = "Stop"
if ($env:OS -ne "Windows_NT") { throw "Run this script on Windows x64 with Rust MSVC and Node.js installed." }
Set-Location (Split-Path $PSScriptRoot -Parent)

if (!$env:TFT_RIOT_PROXY_URL) {
    $localSecrets = Join-Path (Get-Location) ".tmb/secrets.env"
    if (Test-Path $localSecrets) {
        $proxySetting = Get-Content $localSecrets | Where-Object { $_.StartsWith("TFT_RIOT_PROXY_URL=") } | Select-Object -First 1
        if ($proxySetting) { $env:TFT_RIOT_PROXY_URL = $proxySetting.Substring("TFT_RIOT_PROXY_URL=".Length) }
    }
}

function Test-Stage([string]$Name) {
    return $Stage -eq "all" -or $Stage -eq $Name
}

function Invoke-CheckedProcess {
    param([string]$FilePath, [string[]]$ArgumentList, [string]$Label)
    $proc = Start-Process $FilePath -ArgumentList $ArgumentList -PassThru
    if (!$proc.WaitForExit(60000)) {
        $proc.Kill()
        throw "$Label timed out"
    }
    if ($null -eq $proc.ExitCode -or $proc.ExitCode -ne 0) {
        throw "$Label failed: $($proc.ExitCode)"
    }
}

function Get-PackagePaths {
    $metadata = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw "cargo metadata failed" }
    $release = Join-Path $metadata.target_directory "x86_64-pc-windows-msvc/release"
    $work = Join-Path $metadata.target_directory "windows-package"
    return @{
        Release = $release
        Work    = $work
        Payload = Join-Path $work "payload"
    }
}

if (Test-Stage "models") {
    & "$PSScriptRoot/fetch-models.ps1"
}

if (Test-Stage "frontend") {
    npm ci
    if ($LASTEXITCODE) { throw "npm ci failed" }
    npm test
    if ($LASTEXITCODE) { throw "UI checks failed" }
    npm run build
    if ($LASTEXITCODE) { throw "Frontend build failed" }
}

if (Test-Stage "core-test") {
    cargo test -p tft-core --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw "Rust/OCR tests failed" }
}

if (Test-Stage "overlay-test") {
    cargo test -p tft-overlay --lib --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw "Tauri backend tests failed" }
}

if (Test-Stage "tauri-build") {
    npx tauri build --ci --target x86_64-pc-windows-msvc --no-bundle -- --locked
    if ($LASTEXITCODE) { throw "Tauri build failed" }
}

if ($Stage -in @("all", "package-setup", "package-portable", "smoke-test")) {
    $paths = Get-PackagePaths
    $release = $paths.Release
    $work = $paths.Work
    $payload = $paths.Payload
}

if (Test-Stage "package-setup") {
    if (!(Test-Path "$release/tft-overlay.exe")) { throw "Missing release binary at $release/tft-overlay.exe; run tauri-build first." }
    if (Test-Path $work) { Remove-Item $work -Recurse -Force }
    New-Item -ItemType Directory -Force $payload, "dist-windows" | Out-Null
    Copy-Item "$release/tft-overlay.exe" $payload
    Get-ChildItem $release -Filter *.dll | Copy-Item -Destination $payload
    if (!(Test-Path "$payload/DirectML.dll")) { throw "Missing DirectML.dll from ONNX Runtime; refusing to ship an incomplete portable app." }

    # Redistribute the MSVC runtime beside the app so a clean PC does not need Visual Studio.
    $vswhere = "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe"
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($LASTEXITCODE -or !$vs) { throw "Visual C++ build tools not found" }
    $crt = Get-ChildItem "$vs/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT" -Directory | Sort-Object FullName -Descending | Select-Object -First 1
    if (!$crt) { throw "MSVC redistributable runtime not found" }
    Get-ChildItem $crt.FullName -Filter *.dll | Copy-Item -Destination $payload

    Invoke-CheckedProcess "$payload/tft-overlay.exe" @("--self-test") "Release OCR self-test"

    # Map runtime DLLs into the install directory, alongside the main executable.
    $resources = @{}
    Get-ChildItem $payload -Filter *.dll | ForEach-Object { $resources[$_.FullName.Replace('\', '/')] = $_.Name }
    $config = Join-Path $work "bundle.json"
    $configJson = @{ bundle = @{ resources = $resources } } | ConvertTo-Json -Depth 4
    [IO.File]::WriteAllText($config, $configJson, [Text.UTF8Encoding]::new($false))
    npx tauri bundle --ci --target x86_64-pc-windows-msvc --bundles nsis --config $config
    if ($LASTEXITCODE) { throw "NSIS installer build failed" }
    $setup = Get-ChildItem "$release/bundle/nsis/*.exe" | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (!$setup) { throw "NSIS installer not found" }
    Copy-Item $setup.FullName "dist-windows/TFT-Overlay-VN-Setup.exe"
}

if (Test-Stage "package-portable") {
    if (!(Test-Path "$payload/tft-overlay.exe")) { throw "Missing staged payload at $payload; run package-setup first." }
    New-Item -ItemType Directory -Force "dist-windows" | Out-Null
    $compiler = Get-Command makensis.exe -ErrorAction SilentlyContinue
    if ($compiler) { $makensis = $compiler.Source }
    else {
        $makensis = Get-ChildItem "$env:LOCALAPPDATA/tauri", "${env:ProgramFiles(x86)}/NSIS" -Filter makensis.exe -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
    }
    if (!$makensis) { throw "makensis.exe not found after Tauri bundling" }
    $hashes = (Get-ChildItem $payload -File | Sort-Object Name | Get-FileHash -Algorithm SHA256).Hash -join ""
    $hash = [System.Security.Cryptography.SHA256]::Create()
    try { $payloadId = ([BitConverter]::ToString($hash.ComputeHash([Text.Encoding]::UTF8.GetBytes($hashes)))).Replace('-', '').Substring(0, 16) }
    finally { $hash.Dispose() }
    $portable = Join-Path (Get-Location) "dist-windows/TFT-Overlay-VN-Portable.exe"
    & $makensis "/DPAYLOAD_DIR=$payload" "/DPAYLOAD_ID=$payloadId" "/DOUTPUT_FILE=$portable" "$PSScriptRoot/portable.nsi"
    if ($LASTEXITCODE) { throw "Portable launcher build failed" }
    Get-FileHash dist-windows/*.exe -Algorithm SHA256 | ForEach-Object { "$($_.Hash)  $([IO.Path]::GetFileName($_.Path))" } | Set-Content dist-windows/SHA256SUMS.txt
    Get-ChildItem dist-windows | Format-Table Name, Length
}

if (Test-Stage "smoke-test") {
    $portable = (Resolve-Path "dist-windows/TFT-Overlay-VN-Portable.exe").Path
    if ($env:GITHUB_ACTIONS -eq "true") {
        $setupExe = (Resolve-Path "dist-windows/TFT-Overlay-VN-Setup.exe").Path
        $installDir = Join-Path $work "install-test"
        Invoke-CheckedProcess $setupExe @("/S", "/D=$installDir") "Installer smoke test"
        Invoke-CheckedProcess "$installDir/tft-overlay.exe" @("--self-test") "Installed OCR self-test"
    }
    Invoke-CheckedProcess $portable @("--self-test") "Portable extraction/OCR self-test"
}
