$ErrorActionPreference='Stop'
$kit='D:\launcher'
New-Item -ItemType Directory -Path $kit,dist -Force|Out-Null
Copy-Item 'README.md','bin/AllAITools.exe','release/README.txt','release/windows.json','release/python.txt' -Destination $kit
if(Test-Path components/portable.7z){
    $archive="$PWD\dist\AllAITools-Windows-x64.7z"
    Move-Item -LiteralPath components/portable.7z -Destination $archive
}else{
    $archive="$PWD\dist\AllAITools-Windows-x64.zip"
    Move-Item -LiteralPath components/core.zip -Destination $archive
    Move-Item -LiteralPath components/autopsy.zip -Destination dist/AllAITools-Autopsy-x64.zip
}
Push-Location $kit
try{
    7z a -mx=3 -mmt=4 $archive .\*
    if($LASTEXITCODE){throw 'Cannot add launcher to kit'}
}finally{Pop-Location}
foreach($f in Get-ChildItem dist -File){
    if($f.Length -ge 2GB){throw 'Release file exceeds GitHub limit'}
}
