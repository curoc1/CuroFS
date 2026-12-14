param([string]$MakeNSIS="makensis.exe")
$ErrorActionPreference="Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
$out=Join-Path $PWD 'artifacts\publish-v2'
New-Item -ItemType Directory -Force $out | Out-Null
cargo build --release --locked
if($LASTEXITCODE){throw 'Cargo build failed'}
$meta=cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-gnu | ConvertFrom-Json
if($LASTEXITCODE){throw 'cargo metadata failed'}
$release=Join-Path $meta.target_directory 'release'
foreach($exe in @('CuroFS.exe','curofs-cli.exe')){
 Copy-Item -LiteralPath (Join-Path $release $exe) -Destination $out
}
$zip=Join-Path $PWD 'artifacts\rclone.zip'
if(!(Test-Path $zip)){
 Invoke-WebRequest 'https://downloads.rclone.org/v1.74.3/rclone-v1.74.3-windows-amd64.zip' -OutFile $zip
}
if((Get-FileHash $zip).Hash -ne 'ECB0ED9006E0D1A693757007716A11DAB6C2CDE6DAC3F2FD87DA962EAA73D11D'){throw 'rclone SHA256'}
Expand-Archive -LiteralPath $zip -DestinationPath artifacts\rclone -Force
Copy-Item -LiteralPath 'artifacts\rclone\rclone-v1.74.3-windows-amd64\rclone.exe' -Destination $out
$licenses=foreach($pkg in $meta.packages | Where-Object source -Like 'registry*'){
 "=== $($pkg.name) $($pkg.version) | $($pkg.license) ==="
 "https://crates.io/crates/$($pkg.name)/$($pkg.version)"
 foreach($file in Get-ChildItem (Split-Path $pkg.manifest_path) -File | Where-Object Name -Match '^(LICEN[SC]E|NOTICE|COPYING)(\.|-|$)'){
  Get-Content -LiteralPath $file.FullName -Raw -Encoding utf8
 }
}
(@(Get-Content docs\licenses\rclone.txt -Raw) + $licenses) | Set-Content "$out\THIRD-PARTY.txt" -Encoding utf8
& "$out\curofs-cli.exe" version
if($LASTEXITCODE){throw 'CLI smoke test failed'}
& $MakeNSIS /INPUTCHARSET UTF8 /V2 setup\CuroFS.nsi
if($LASTEXITCODE){throw 'NSIS failed'}
Get-FileHash artifacts\CuroFS-Setup-v2.0.0-x64.exe | Format-List
