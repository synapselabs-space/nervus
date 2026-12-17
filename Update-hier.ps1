# Entpackt die neueste ZIP aus dist und installiert oder aktualisiert Nervus auf diesem PC.
$ErrorActionPreference='Stop'
$zip=Get-ChildItem "$PSScriptRoot\dist\Nervus-*.zip" | Sort-Object LastWriteTime | Select-Object -Last 1
$temp=Join-Path $env:TEMP "nervus-setup-$(Get-Random)"
Expand-Archive $zip.FullName $temp
& "$((Get-ChildItem $temp -Directory | Select-Object -First 1).FullName)\Install.ps1"
Remove-Item $temp -Recurse -Force
