$ErrorActionPreference='Stop'
$kit='D:\kit'
New-Item -ItemType Directory -Path $kit,'dist' -Force | Out-Null
foreach($name in 'agents','native','extras','python'){
    7z x "components/$name.zip" "-o$kit" -y -bso0
    if($LASTEXITCODE){throw "Could not expand $name"}
}
Copy-Item -LiteralPath 'README.md','bin/AllAITools.exe','release/README.txt','release/windows.json','release/python.txt' -Destination $kit
$index=Get-ChildItem "$kit/Tools" -Directory | ForEach-Object {
    $f=Join-Path $_.FullName active.json
    if(Test-Path $f){
        $item=Get-Content $f -Raw|ConvertFrom-Json
        $program=Join-Path $kit $item.exe
        if([IO.Path]::IsPathRooted($item.exe) -or (Get-FileHash -LiteralPath $program).Hash -ne $item.hash){throw "Bad entry $f"}
        [PSCustomObject]@{tool=$_.Name;version=$item.version;path=$item.exe;sha256=$item.hash}
    }
}
if($index.Count -ne 27){throw "Expected 27 tool programs, found $($index.Count)"}
$index|ConvertTo-Json | Set-Content "$kit/TOOLS.json"
$index|Format-Table tool,version
$zip="$PWD\dist\AllAITools-Windows-x64.zip"
Push-Location $kit
7z a -tzip -mx=1 -mmt=4 $zip .\*
if($LASTEXITCODE){throw 'Could not archive kit'}
Pop-Location
if((Get-Item $zip).Length -ge 2GB){throw 'ZIP over release size limit'}
