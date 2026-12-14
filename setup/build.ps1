param([string]$MakeNSIS = "makensis.exe")
$ErrorActionPreference="Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
$base=(Get-Location).Path
$out=Join-Path $base 'artifacts\publish'
New-Item -ItemType Directory -Force $out | Out-Null
$zip=Join-Path $base 'artifacts\rclone.zip'
if(!(Test-Path $zip)){
    Invoke-WebRequest 'https://downloads.rclone.org/v1.74.3/rclone-v1.74.3-windows-amd64.zip' -OutFile $zip
}
if((Get-FileHash $zip).Hash -ne 'ECB0ED9006E0D1A693757007716A11DAB6C2CDE6DAC3F2FD87DA962EAA73D11D'){throw 'rclone SHA256'}
foreach($project in @('Cli','Agent','App')){
    dotnet publish "src\CuroFS.$project" -r win-x64 -c Release --self-contained true -p:DebugType=None -p:DebugSymbols=false -o $out
    if($LASTEXITCODE){throw 'Publish failed'}
}
Expand-Archive -LiteralPath $zip -DestinationPath artifacts\rclone -Force
Copy-Item -LiteralPath 'artifacts\rclone\rclone-v1.74.3-windows-amd64\rclone.exe' -Destination $out
Copy-Item -LiteralPath 'docs\licenses' -Destination $out -Recurse -Force
$items=Get-ChildItem -LiteralPath $out -Recurse
$lines=foreach($item in $items | Sort-Object FullName -Descending){
    $rel=$item.FullName.Substring($out.Length+1)
    if($item.PSIsContainer){'RMDir "$INSTDIR\'+$rel+'"'}else{'Delete "$INSTDIR\'+$rel+'"'}
}
$lines | Set-Content artifacts\remove.nsh -Encoding utf8BOM
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /out:artifacts\WinFspInstall.exe setup\WinFspInstall.cs
if($LASTEXITCODE){throw 'Prerequisite helper build failed'}
& $MakeNSIS /INPUTCHARSET UTF8 /V2 setup\CuroFS.nsi
if($LASTEXITCODE){throw 'NSIS failed'}
Get-FileHash artifacts\CuroFS-Setup-v1.0.0-x64.exe | Format-List
