# Removes the program. Measurements and statistics stay in %LOCALAPPDATA%\<name>.
$ErrorActionPreference='Stop'
$brand=Get-Content -LiteralPath "$PSScriptRoot\brand.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$name=$brand.name; $id=$brand.id
if($name -notmatch '^[A-Za-z0-9 ]+$' -or $id -notmatch '^[A-Za-z0-9.]+$'){return}
$root=Join-Path $env:LOCALAPPDATA "Programs\$name"
if($PSScriptRoot -ne $root -or (Get-Item -LiteralPath $root).LinkType){return}
$exe=Join-Path $root 'runtime\pythonw.exe'
Add-Type -Namespace SynapseSetup -Name Win -MemberDefinition '[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c,string t); [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);'
function Get-App{Get-Process pythonw -ErrorAction SilentlyContinue | Where-Object Path -eq $exe}
$window=[SynapseSetup.Win]::FindWindowW($id,[NullString]::Value)
if($window -ne [IntPtr]::Zero -and (Get-App)){[void][SynapseSetup.Win]::PostMessageW($window,0x8102,[IntPtr]::Zero,[IntPtr]::Zero)}
for($i=0;$i -lt 40 -and (Get-App);$i++){Start-Sleep -Milliseconds 500}
if(Get-App){return}
$shell=New-Object -ComObject WScript.Shell
foreach($place in 'Programs','Desktop'){
 $file=Join-Path ([Environment]::GetFolderPath($place)) "$name.lnk"
 if((Test-Path -LiteralPath $file) -and $shell.CreateShortcut($file).TargetPath -eq $exe){Remove-Item -LiteralPath $file}
}
$run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$value=(Get-ItemProperty $run -ErrorAction SilentlyContinue).$name
if($value -and $value.Contains($exe)){Remove-ItemProperty $run $name}
foreach($key in "HKCU:\Software\Classes\AppUserModelId\$id","HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$id"){Remove-Item -LiteralPath $key -Recurse -ErrorAction SilentlyContinue}
Set-Location $env:SystemRoot
Remove-Item -LiteralPath $root -Recurse -Force
