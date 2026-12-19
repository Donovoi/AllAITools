# The job runs only on a new Windows VM. Administrative MSI extraction leaves
# the redistributable application, JRE and notices in the portable tree.
$ErrorActionPreference='Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted'){throw 'Disposable runner required'}
function Get-VerifiedDownload($url,$file,$sha){
    curl.exe -fsSL --proto '=https' --proto-redir '=https' --retry 3 --max-time 600 $url -o $file
    if($LASTEXITCODE -or (Get-FileHash -LiteralPath $file).Hash -ne $sha){throw "Invalid download $url"}
}
function Add-DesktopTool($id,$version,$exe,$digest,$asset){
    if(!$exe -or (Get-FileHash -LiteralPath $exe.FullName).Hash -ne $digest){throw "Unrecognized $id entry point"}
    $entry=[ordered]@{version=$version;exe=[IO.Path]::GetRelativePath($kit,$exe.FullName);hash=$digest.ToLowerInvariant();release=0;asset=$asset;managed=$false}
    $entry | ConvertTo-Json | Set-Content "$kit/Tools/$id/active.json" -Encoding utf8NoBOM
    Write-Host "Verified $($entry.exe)"
}
$pkg=Get-Content "$PSScriptRoot/windows.json" -Raw|ConvertFrom-Json | Where-Object id -eq 'autopsy'
$msi="$env:RUNNER_TEMP\autopsy.msi"
Get-VerifiedDownload $pkg.url $msi $pkg.sha256
$dest="$kit\Tools\autopsy\portable"
$proc=Start-Process -FilePath msiexec.exe -ArgumentList "/a $msi /qn /norestart TARGETDIR=$dest /l*v $env:RUNNER_TEMP\autopsy.log" -WindowStyle Hidden -Wait -PassThru
if($proc.ExitCode){throw "Autopsy extraction failed $($proc.ExitCode)"}
# An administrative image contains an extra deployment database at its root.
Get-ChildItem $dest -Filter '*.msi' -File | ForEach-Object { Remove-Item -LiteralPath $_.FullName }
$auto=Get-ChildItem $dest -Filter autopsy64.exe -File -Recurse | Select-Object -First 1
Add-DesktopTool autopsy '4.23.1' $auto 'EE790ADFCF8436D7B128DDB43D6F6DF1A8404DF7612972B2BEF7022B4F27BF69' $pkg.sha256
Get-ChildItem $dest -Recurse -File | Where-Object Name -in 'jvm.dll','java.exe','LICENSE.txt','NOTICE.txt' | Select-Object -First 12 FullName | Format-List
if(!(Get-ChildItem $dest -Recurse -Filter 'jvm.dll')){throw 'Autopsy private Java runtime missing'}
# Use only Wireshark's application files. Never package packet capture drivers.
$wire="$env:RUNNER_TEMP\wireshark.exe"
$hash='7663C5EE8E7D3B4155FF165916C7948866D7D5743CB76A962E9640171776F56B'
Get-VerifiedDownload 'https://www.wireshark.org/download/win64/all-versions/Wireshark-5.0.1-x64.exe' $wire $hash
$destination="$kit\Tools\wireshark\portable"
7z x $wire "-o$destination" -y -bso0 '-xr!*npcap*' '-xr!*usbpcap*' '-xr!*winpcap*' '-x!$PLUGINSDIR' '-x!$TEMP' '-x!$SYSDIR'
if($LASTEXITCODE){throw 'Wireshark extraction failed'}
$files=Get-ChildItem $destination -File -Recurse
$files|Where-Object Name -match 'COPYING|LICENSE|\.exe$'|Select-Object -ExpandProperty Name
if($files | Where-Object Name -match 'npcap|winpcap|usbpcap|\.sys$'){throw 'Unexpected driver in Wireshark tree'}
$exe=$files | Where-Object Name -eq 'Wireshark.exe'|Select-Object -First 1
Add-DesktopTool wireshark '5.0.1' $exe '3A05D0548E2C0E9E8E216EC05E73E1AE1A378F04197C9C64A5CA8C260CCE8C10' $hash
Get-VerifiedDownload 'https://www.wireshark.org/download/src/all-versions/wireshark-5.0.1.tar.xz' "$kit/Sources/wireshark-5.0.1.tar.xz" '5be0b0432a0d9db9a178d71ac3f58b7fc6b53471bfcbdd18be93d4caf79aa251'
