param([Parameter(Mandatory)][string]$V1Dir)
$ErrorActionPreference='Stop'
$dir=[IO.Directory]::CreateTempSubdirectory("CuroFS-v1-").FullName
Add-Type -Path (Join-Path $V1Dir "CuroFS.Core.dll")
$p=[CuroFS.Core.DriveProfile]::new()
$p.Name='Fixture'
$p.Host='localhost'
$p.Username='test'
$p.ProtectedSecret=[CuroFS.Core.DriveProfile]::Protect('CuroFS test Ş')
$p.Folders.Add([CuroFS.Core.Folder]::new("Bir","/first"))
$p.Folders.Add([CuroFS.Core.Folder]::new("İki","/second"))
$all=[Collections.Generic.List[CuroFS.Core.DriveProfile]]::new()
$all.Add($p)
([CuroFS.Core.ProfileStore]::new($dir)).Save($all)
$dir
