# Testet und baut Nervus, installiert es auf diesem PC und startet es.
# -NurBauen: nichts installieren. -Leise: danach nur neben der Uhr starten, ohne Fenster.
param([switch]$NurBauen, [switch]$Leise)
$ErrorActionPreference = 'Stop'
$cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
if (-not $cargo) { $cargo = "$HOME\.cargo\bin\cargo.exe" }
if (-not (Test-Path $cargo)) { throw 'Rust fehlt. Einmalig von https://rustup.rs installieren, dazu die Visual Studio Build Tools mit "Desktopentwicklung mit C++".' }

Push-Location "$PSScriptRoot\app"
try {
  & $cargo test --workspace
  if ($LASTEXITCODE) { throw 'Die Tests sind fehlgeschlagen, es wurde nichts installiert.' }
  & $cargo build --release
  if ($LASTEXITCODE) { throw 'Das Bauen ist fehlgeschlagen, es wurde nichts installiert.' }
} finally { Pop-Location }
$built = "$PSScriptRoot\app\target\release\nervus.exe"
if ($NurBauen) { "Fertig: $built"; return }

$folder = "$env:LOCALAPPDATA\Programs\Nervus"; $exe = "$folder\nervus.exe"
# Das laufende Nervus speichert und beendet sich selbst.
$running = @(Get-Process nervus -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe })
if ($running) {
  Start-Process $exe -ArgumentList '--quit' -Wait
  $running | ForEach-Object { if (-not $_.WaitForExit(3000)) { Stop-Process -Id $_.Id -Force; $_.WaitForExit() } }
}
New-Item -ItemType Directory $folder -Force | Out-Null
Copy-Item $built $exe -Force
$link = (New-Object -ComObject WScript.Shell).CreateShortcut("$([Environment]::GetFolderPath('Desktop'))\Nervus.lnk")
$link.TargetPath = $exe; $link.WorkingDirectory = $folder; $link.Save()
if ($Leise) { Start-Process $exe -ArgumentList '--tray' } else { Start-Process $exe }
"Installiert und gestartet: $exe"
