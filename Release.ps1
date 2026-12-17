# Builds a release: tests, builds and signs Nervus and puts both files into dist.
# -Draft: also uploads them to GitHub as a draft. Nobody gets it until a maintainer publishes the draft.
# Needs the private update key. Without it installed copies refuse the update, so never lose or share it.
param([switch]$Draft, [string]$Key = "$HOME\.synapse\nervus-update.key")
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Key)) { throw "The update key is missing: $Key" }
& "$PSScriptRoot\Build.ps1" -BuildOnly

$version = (Select-String "$PSScriptRoot\app\nervus\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$dist = "$PSScriptRoot\dist"; $setup = "$dist\Nervus-Setup.exe"
New-Item -ItemType Directory $dist -Force | Out-Null
Copy-Item "$PSScriptRoot\app\target\release\nervus.exe" $setup -Force
$built = (Get-Item $setup).VersionInfo.ProductVersion
if ($built -ne $version) { throw "nervus.rc says $built, Cargo.toml says $version." }

# The private key is stored as D, X and Y in hex, 32 bytes each.
$hex = [IO.File]::ReadAllText($Key).Trim()
$part = { param($i) ,[byte[]](0..31 | ForEach-Object { [Convert]::ToByte($hex.Substring(64 * $i + 2 * $_, 2), 16) }) }
$numbers = New-Object Security.Cryptography.ECParameters
$numbers.Curve = [Security.Cryptography.ECCurve+NamedCurves]::nistP256
$point = New-Object Security.Cryptography.ECPoint
$point.X = & $part 1; $point.Y = & $part 2
$numbers.D = & $part 0; $numbers.Q = $point
$signer = [Security.Cryptography.ECDsa]::Create($numbers)
$hash = -join ([Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes($setup)) | ForEach-Object { $_.ToString('x2') })
$bytes = $signer.SignData([Text.Encoding]::ASCII.GetBytes("nervus $version $hash"), [Security.Cryptography.HashAlgorithmName]::SHA256)
$signature = -join ($bytes | ForEach-Object { $_.ToString('x2') })
[IO.File]::WriteAllText("$dist\nervus-update.txt", "$version`n$hash`n$signature`n")
"Signed: Nervus $version in $dist"

if ($Draft) {
  if (git -C $PSScriptRoot status --porcelain) { throw 'Commit and push everything first.' }
  $commit = git -C $PSScriptRoot rev-parse HEAD
  gh release create "v$version" $setup "$dist\nervus-update.txt" --repo synapselabs-space/nervus --target $commit --title "Nervus $version" --notes-file "$PSScriptRoot\docs\release-notes.md" --draft
  if ($LASTEXITCODE) { throw 'The draft could not be created.' }
}
