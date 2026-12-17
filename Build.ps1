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

# The same program installs itself when it is called setup. It also ends a running Nervus before.
$setup = "$PSScriptRoot\app\target\release\Nervus-Setup.exe"
Copy-Item $built $setup -Force
$start = @{ FilePath = $setup; PassThru = $true }
if ($Tray) { $start.ArgumentList = '--tray' }
$run = Start-Process @start
$run.WaitForExit()
if ($run.ExitCode) { throw 'The installation failed.' }
"Installed and started: $env:LOCALAPPDATA\Programs\Nervus\nervus.exe"
