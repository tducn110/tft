$ErrorActionPreference = "Stop"
if ($env:OS -ne "Windows_NT") { throw "Run this script on Windows x64 with Rust MSVC and Node.js installed." }
Set-Location (Split-Path $PSScriptRoot -Parent)

& "$PSScriptRoot/fetch-models.ps1"
npm ci
if ($LASTEXITCODE) { throw "npm ci failed" }
npm test
if ($LASTEXITCODE) { throw "UI checks failed" }
cargo test -p tft-core --locked --target x86_64-pc-windows-msvc
if ($LASTEXITCODE) { throw "Rust/OCR tests failed" }
npx tauri build --ci --target x86_64-pc-windows-msvc --no-bundle -- --locked
if ($LASTEXITCODE) { throw "Tauri build failed" }
cargo test -p tft-overlay --lib --locked --target x86_64-pc-windows-msvc
if ($LASTEXITCODE) { throw "Tauri backend tests failed" }

$metadata = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
if ($LASTEXITCODE) { throw "cargo metadata failed" }
$release = Join-Path $metadata.target_directory "x86_64-pc-windows-msvc/release"
$work = Join-Path $metadata.target_directory "windows-package"
$payload = Join-Path $work "payload"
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

$check = Start-Process "$payload/tft-overlay.exe" -ArgumentList "--self-test" -PassThru
if (!$check.WaitForExit(60000)) { $check.Kill(); throw "Release OCR self-test timed out" }
if ($check.ExitCode -ne 0) { throw "Release OCR self-test failed: $($check.ExitCode)" }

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
if ($env:GITHUB_ACTIONS -eq "true") {
    $installDir = Join-Path $work "install-test"
    $check = Start-Process $setup.FullName -ArgumentList "/S", "/D=$installDir" -PassThru
    if (!$check.WaitForExit(60000)) { $check.Kill(); throw "Installer smoke test timed out" }
    if ($check.ExitCode -ne 0) { throw "Silent installation failed: $($check.ExitCode)" }
    $check = Start-Process "$installDir/tft-overlay.exe" -ArgumentList "--self-test" -PassThru
    if (!$check.WaitForExit(60000)) { $check.Kill(); throw "Installed OCR self-test timed out" }
    if ($check.ExitCode -ne 0) { throw "Installed OCR self-test failed: $($check.ExitCode)" }
}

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

$check = Start-Process $portable -ArgumentList "--self-test" -PassThru
if (!$check.WaitForExit(60000)) { $check.Kill(); throw "Portable extraction/OCR self-test timed out" }
if ($check.ExitCode -ne 0) { throw "Portable extraction/OCR self-test failed: $($check.ExitCode)" }
Get-FileHash dist-windows/*.exe -Algorithm SHA256 | ForEach-Object { "$($_.Hash)  $([IO.Path]::GetFileName($_.Path))" } | Set-Content dist-windows/SHA256SUMS.txt
Get-ChildItem dist-windows | Format-Table Name, Length
