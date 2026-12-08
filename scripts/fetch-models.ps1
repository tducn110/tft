param(
    [string]$Dest = "crates/tft-core/models"
)

$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $Dest | Out-Null

$Models = @(
    @{
        Name = "pp-ocrv5_mobile_det.onnx"
        Url  = "https://github.com/GreatV/oar-ocr/releases/download/v0.3.0/pp-ocrv5_mobile_det.onnx"
        Sha  = "1EB7B4F7AB657EBD1C66D5F79BCA7497F29768A2E3C15E52DAECBBA1A8E4A039"
    },
    @{
        Name = "latin_pp-ocrv5_mobile_rec.onnx"
        Url  = "https://github.com/GreatV/oar-ocr/releases/download/v0.3.0/latin_pp-ocrv5_mobile_rec.onnx"
        Sha  = "E3A6BFEEA1C8A01D6FCCFD480A0BD363FD907F8C65931E228BB2736F5C3E142F"
    },
    @{
        Name = "ppocrv5_latin_dict.txt"
        Url  = "https://github.com/GreatV/oar-ocr/releases/download/v0.3.0/ppocrv5_latin_dict.txt"
        Sha  = "CCBCC45730B3FBBD9050C5BC74DB6A99067141EF1035E3D14889A84A6B9B1AFF"
    }
)

foreach ($m in $Models) {
    $Target = Join-Path $Dest $m.Name
    if ((Test-Path $Target) -and ((Get-FileHash $Target -Algorithm SHA256).Hash -eq $m.Sha)) {
        Write-Host "OK (cached): $($m.Name)"
        continue
    }
    Write-Host "Downloading $($m.Name)..."
    $Tmp = "$Target.tmp"
    Invoke-WebRequest -Uri $m.Url -OutFile $Tmp -UseBasicParsing -TimeoutSec 120
    $Actual = (Get-FileHash $Tmp -Algorithm SHA256).Hash
    if ($Actual -ne $m.Sha) {
        Remove-Item $Tmp -Force
        throw "SHA256 mismatch for $($m.Name): expected $($m.Sha), got $Actual"
    }
    Move-Item -Path $Tmp -Destination $Target -Force
}
