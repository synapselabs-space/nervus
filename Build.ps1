# Baut das ZIP zum Weitergeben und das Paket fuer den Microsoft Store.
param([string]$IdentityName='SynapseLabs.Nervus',[string]$Publisher='CN=PLACEHOLDER',[string]$PublisherName='Synapse Labs')
$ErrorActionPreference='Stop'
$here=$PSScriptRoot; $out=Join-Path $here 'dist'
$brand=Get-Content "$here\src\brand.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$work=Join-Path $out 'work'
if(Test-Path $work){Remove-Item $work -Recurse -Force}
$setup="$work\$($brand.name)-$($brand.version)"; $app="$setup\app"
New-Item -ItemType Directory $app -Force | Out-Null
foreach($f in 'nervus.pyw','games.py','discord.py','lang.py','licensing.py','report.py','shortcut_id.py','brand.json','app.ico','logo.png','synapse.png','Manrope.ttf','Manrope-OFL.txt'){Copy-Item "$here\src\$f" $app}
$python=if(Test-Path "$here\runtime"){"$here\runtime"}else{"$here\..\v3\runtime"}; Copy-Item $python $app -Recurse
Copy-Item "$here\installer\Uninstall.ps1" $app
Copy-Item "$here\installer\Install.cmd","$here\installer\Install.ps1" $setup
# Der private Schluessel darf nie in einem Paket landen.
$key="$here\Lizenz-PRIVAT\private-key.txt"
if(Test-Path $key){
 $secret=(Get-Content $key -Raw).Trim().Substring(128)
 $leak=Get-ChildItem $setup -Recurse -File | Where-Object {$_.Length -lt 1MB -and [IO.File]::ReadAllText($_.FullName).Contains($secret)}
 if($leak){throw "Privater Schluessel gefunden in $($leak.FullName)"}
}
$zip="$out\$($brand.name)-$($brand.version).zip"
Compress-Archive -Path $setup -DestinationPath $zip -Force

# Store-Paket
$store="$work\store"; New-Item -ItemType Directory "$store\Assets" -Force | Out-Null
Copy-Item $app $store -Recurse
Remove-Item "$store\app\Uninstall.ps1"
Add-Type -AssemblyName System.Drawing
$logo=[Drawing.Image]::FromFile("$here\Logo\Nervus-1024.png")
foreach($x in @(@('StoreLogo',50),@('Square44',44),@('Square150',150))){
 $b=[Drawing.Bitmap]::new($x[1],$x[1]);$g=[Drawing.Graphics]::FromImage($b);$g.InterpolationMode='HighQualityBicubic';$g.PixelOffsetMode='Half'
 $g.DrawImage($logo,0,0,$x[1],$x[1]);$g.Dispose();$b.Save("$store\Assets\$($x[0]).png");$b.Dispose()
}
$logo.Dispose()
$xml=[IO.File]::ReadAllText("$here\store\AppxManifest.xml").Replace('Name="IDENTITY_NAME"',"Name=`"$IdentityName`"").Replace('Publisher="PUBLISHER"',"Publisher=`"$Publisher`"").Replace('>PUBLISHER_NAME<',">$PublisherName<").Replace('VERSION.0',"$($brand.version).0").Replace('APP_NAME',$brand.name)
[IO.File]::WriteAllText("$store\AppxManifest.xml",$xml)
$make=Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" -ErrorAction SilentlyContinue | Sort-Object FullName | Select-Object -Last 1
if($make){
 & $make.FullName pack /o /d $store /p "$out\$($brand.name)-$($brand.version).msix" | Select-Object -Last 4
 if($LASTEXITCODE){throw 'Store-Paket fehlgeschlagen'}
}else{Write-Warning 'makeappx fehlt, Store-Paket uebersprungen.'}
foreach($k in 'donate_url','buy_url','privacy_url','imprint_url','update_url','discord_id'){if(!$brand.$k){Write-Warning "brand.json: $k ist noch leer"}}
if($Publisher -eq 'CN=PLACEHOLDER'){Write-Warning 'Store-Kennung ist noch ein Platzhalter (Partner Center).'}
Remove-Item $work -Recurse -Force
Get-ChildItem $out -File | Select-Object Name,@{n='MB';e={[math]::Round($_.Length/1MB,1)}} | Format-Table -AutoSize
