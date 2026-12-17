# Installs or updates the app for the current user. No administrator rights needed.
$ErrorActionPreference='Stop'
$source=Join-Path $PSScriptRoot 'app'
$brand=Get-Content -LiteralPath "$source\brand.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$name=$brand.name; $id=$brand.id
if($name -notmatch '^[A-Za-z0-9 ]+$' -or $id -notmatch '^[A-Za-z0-9.]+$'){throw 'Invalid brand.json'}
$root=Join-Path $env:LOCALAPPDATA "Programs\$name"
$exe=Join-Path $root 'runtime\pythonw.exe'
Add-Type -Namespace SynapseSetup -Name Win -MemberDefinition '[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c,string t); [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l); [DllImport("shell32.dll",CharSet=CharSet.Unicode)] public static extern void SHChangeNotify(int e,uint f,string a,IntPtr b);'
function Get-App{Get-Process pythonw -ErrorAction SilentlyContinue | Where-Object Path -eq $exe}

# Let a running version save and close itself.
$window=[SynapseSetup.Win]::FindWindowW($id,[NullString]::Value)
if($window -ne [IntPtr]::Zero){[void][SynapseSetup.Win]::PostMessageW($window,0x8102,[IntPtr]::Zero,[IntPtr]::Zero)}
for($i=0;$i -lt 40 -and (Get-App);$i++){Start-Sleep -Milliseconds 500}
if(Get-App){throw "$name is still running. Please quit it and try again."}

New-Item -ItemType Directory $root -Force | Out-Null
Copy-Item -Path "$source\*" -Destination $root -Recurse -Force
Get-ChildItem -LiteralPath $root -Recurse -File | Unblock-File

$shell=New-Object -ComObject WScript.Shell
foreach($place in 'Programs','Desktop'){
 $file=Join-Path ([Environment]::GetFolderPath($place)) "$name.lnk"
 $link=$shell.CreateShortcut($file)
 $link.TargetPath=$exe; $link.Arguments="`"$root\nervus.pyw`""; $link.WorkingDirectory=$root; $link.IconLocation="$root\app.ico,0"; $link.Description='Made by Synapse Labs'
 $link.Save()
 & "$root\runtime\python.exe" "$root\shortcut_id.py" $file $id
}
$key="HKCU:\Software\Classes\AppUserModelId\$id"
New-Item $key -Force | Out-Null
Set-ItemProperty $key DisplayName $name; Set-ItemProperty $key IconUri "$root\app.ico"
$key="HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$id"
New-Item $key -Force | Out-Null
$ps=Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
$values=@{DisplayName=$name;DisplayVersion=$brand.version;Publisher='Synapse Labs';DisplayIcon="$root\app.ico";InstallLocation=$root;URLInfoAbout=$brand.website;UninstallString="`"$ps`" -NoProfile -ExecutionPolicy Bypass -File `"$root\Uninstall.ps1`""}
foreach($v in $values.GetEnumerator()){Set-ItemProperty $key $v.Key $v.Value}
foreach($v in 'NoModify','NoRepair'){Set-ItemProperty $key $v 1 -Type DWord}
[SynapseSetup.Win]::SHChangeNotify(0x08000000,0x1000,[NullString]::Value,[IntPtr]::Zero)
if($args -notcontains '-NoStart'){Start-Process explorer.exe -ArgumentList "`"$(Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk")`""}
Write-Host "$name $($brand.version) installed."
