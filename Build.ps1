# Tests and builds Nervus, installs it on this PC and starts it.
# -BuildOnly: do not install. -Tray: start next to the clock, without a window.
param([switch]$BuildOnly, [switch]$Tray)
$ErrorActionPreference = 'Stop'
$cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
if (-not $cargo) { $cargo = "$HOME\.cargo\bin\cargo.exe" }
if (-not (Test-Path $cargo)) { throw 'Rust is missing. Install it from https://rustup.rs, together with the Visual Studio Build Tools and "Desktop development with C++".' }

Push-Location "$PSScriptRoot\app"
try {
  & $cargo test --workspace
  if ($LASTEXITCODE) { throw 'The tests failed, nothing was installed.' }
  & $cargo build --release
  if ($LASTEXITCODE) { throw 'The build failed, nothing was installed.' }
} finally { Pop-Location }
$built = "$PSScriptRoot\app\target\release\nervus.exe"
if ($BuildOnly) { "Done: $built"; return }

$folder = "$env:LOCALAPPDATA\Programs\Nervus"; $exe = "$folder\nervus.exe"
# A running Nervus saves everything and ends by itself.
$running = @(Get-Process nervus -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe })
if ($running) {
  Start-Process $exe -ArgumentList '--quit' -Wait
  $running | ForEach-Object { if (-not $_.WaitForExit(3000)) { Stop-Process -Id $_.Id -Force; $_.WaitForExit() } }
}
New-Item -ItemType Directory $folder -Force | Out-Null
Copy-Item $built $exe -Force
$link = (New-Object -ComObject WScript.Shell).CreateShortcut("$([Environment]::GetFolderPath('Desktop'))\Nervus.lnk")
$link.TargetPath = $exe; $link.WorkingDirectory = $folder; $link.Save()
if ($Tray) { Start-Process $exe -ArgumentList '--tray' } else { Start-Process $exe }
"Installed and started: $exe"
