$ErrorActionPreference='Stop'
$kit='D:\kit'
New-Item -ItemType Directory -Path $kit,'dist' -Force | Out-Null
foreach($name in 'agents','native','extras','python'){
    7z x "components/$name.zip" "-o$kit" -y -bso0
    if($LASTEXITCODE){throw "Could not expand $name"}
}
# Timeline Explorer targets .NET 10 Desktop. Use the private runtime even on
# clean hosts that have no SDK or runtime installed. Hashes from Microsoft
# https://builds.dotnet.microsoft.com/dotnet/release-metadata/10.0/releases.json
$runtime="$kit/Tools/dotnet"
function Add-Runtime($rel,$sha512){
    $archive=Join-Path $env:RUNNER_TEMP (Split-Path $rel -Leaf)
    curl.exe -fsSL --proto '=https' --proto-redir '=https' --retry 3 --max-time 240 "https://builds.dotnet.microsoft.com/dotnet/$rel" -o $archive
    if($LASTEXITCODE -or (Get-FileHash $archive -Algorithm SHA512).Hash -ne $sha512){throw "Runtime validation failed for $rel"}
    7z x "$archive" "-o$runtime" -y -bso0
    if($LASTEXITCODE){throw "Runtime extraction failed for $rel"}
}
Add-Runtime 'WindowsDesktop/10.0.16/windowsdesktop-runtime-10.0.16-win-x64.zip' '081637c3a6da892d79d44b7590bbfb5d773788999b91b56dc3a944bc292f5c52a158861b3d71f685037702604aec89e48b2d938407d44b582eb80513de361a76'
if(!(Test-Path "$runtime/shared/Microsoft.NETCore.App/10.0.16/coreclr.dll")){
    Add-Runtime 'Runtime/10.0.16/dotnet-runtime-10.0.16-win-x64.zip' '49d59abed15d08c1369a9b8b4441dc472ef95a915d38c0c1090d0b2d6b5fa9e430cf4e6a410629afeab54dac4b3b0d102ebcdc07ae3930f5954dcf8fe0c30858'
}
if(!(Test-Path "$runtime/shared/Microsoft.WindowsDesktop.App/10.0.16/PresentationFramework.dll") -or !(Test-Path "$runtime/host/fxr/10.0.16/hostfxr.dll")){throw 'Incomplete .NET runtime'}
. "$PSScriptRoot/desktop.ps1"
$index=Get-ChildItem "$kit/Tools" -Directory | ForEach-Object {
    $f=Join-Path $_.FullName active.json
    if(Test-Path $f){
        $item=Get-Content $f -Raw|ConvertFrom-Json
        $program=Join-Path $kit $item.exe
        if([IO.Path]::IsPathRooted($item.exe) -or (Get-FileHash -LiteralPath $program).Hash -ne $item.hash){throw "Bad entry $f"}
        [PSCustomObject]@{tool=$_.Name;version=$item.version;path=$item.exe;sha256=$item.hash}
    }
}
if($index.Count -ne 29){throw "Expected 29 tool programs, found $($index.Count)"}
$index|ConvertTo-Json | Set-Content "$kit/TOOLS.json"
$index|Format-Table tool,version
$archive="$PWD\dist\portable.7z"
Push-Location $kit
try{
    7z a -t7z -mx=5 -md=32m -ms=256m -mmt=4 $archive .\*
    if($LASTEXITCODE){throw 'Payload compression failed'}
    if((Get-Item $archive).Length -gt (2GB-32MB)){
        Write-Host 'Use two independent portable ZIPs for the GitHub asset size limit'
        7z a -tzip -mx=1 -mmt=4 "$env:GITHUB_WORKSPACE\dist\core.zip" .\* '-x!Tools\autopsy'
        if($LASTEXITCODE){throw 'Core archive failed'}
        7z a -tzip -mx=1 -mmt=4 "$env:GITHUB_WORKSPACE\dist\autopsy.zip" .\Tools\autopsy
        if($LASTEXITCODE){throw 'Autopsy archive failed'}
        Remove-Item -LiteralPath $archive
    }
}finally{Pop-Location}
Get-ChildItem dist | Format-Table Name,Length
