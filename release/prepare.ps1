param([Parameter(Mandatory)][ValidateSet('native','python','agents','extras')]$Group,
      [Parameter(Mandatory)][string]$Root)
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
$Root=[IO.Path]::GetFullPath($Root)
$Tools=Join-Path $Root Tools
$Temp=Join-Path $env:RUNNER_TEMP "aat-$Group"
function New-Folder($path){[IO.Directory]::CreateDirectory($path) | Out-Null}
New-Folder $Tools
New-Folder $Temp
function Get-Package($uri,$file,$digest=''){
    curl.exe -sSfL --proto '=https' --proto-redir '=https' --retry 3 --max-time 360 $uri -o $file
    if($LASTEXITCODE){throw "Failed to download $uri"}
    if ($digest -and (Get-FileHash -LiteralPath $file).Hash -ne $digest){throw "Bad digest for $uri"}
}
function Expand-Package($file,$dir){
    New-Folder $dir
    7z x $file "-o$dir" -y -bso0
    if($LASTEXITCODE){throw "Extraction failed for $file"}
}
function Get-Source($name,$repo,$ref){
    $file=Join-Path $Temp "$name.zip"
    Get-Package "https://codeload.github.com/$repo/zip/$ref" $file
    $dir=Join-Path $Temp $name
    Expand-Package $file $dir
    (Get-ChildItem -LiteralPath $dir -Directory | Select-Object -First 1).FullName
}
function Register-Tool($id,$path,$version,$release=0,$asset='',$managed=$true){
    $target=Join-Path $Tools $id
    New-Folder $target
    if(!$path -or !(Test-Path -LiteralPath $path -PathType Leaf)){throw "Missing program for $id at $path"}
    $entry=[ordered]@{version=$version;exe=[IO.Path]::GetRelativePath($Root,$path);hash=(Get-FileHash -LiteralPath $path).Hash.ToLowerInvariant();release=[long]$release;asset=$asset;managed=$managed}
    $entry|ConvertTo-Json|Set-Content -LiteralPath "$target/active.json" -Encoding utf8NoBOM
    Write-Host "$id $version -> $($entry.exe)"
}
function Assert-Exit($part){if($LASTEXITCODE){throw "$part exited $LASTEXITCODE"}}
$native=Get-Content "$PSScriptRoot/windows.json" -Raw|ConvertFrom-Json
if($Group -eq 'native'){
    foreach($item in $native){
        if($item.id -in 'autopsy','sqlite','tsk','velo','hayabusa','chainsaw'){continue}
        $id=$item.id
        $dir="$Tools/$id/portable"
        New-Folder $dir
        Write-Host "Checking $id"
        $file="$Temp/$id.download"
        Get-Package $item.url $file $item.sha256
        if($item.url.EndsWith('.exe')){Move-Item -LiteralPath $file -Destination "$dir/$($item.exe)"}
        else{Expand-Package $file $dir}
        $exe=Get-ChildItem $dir -Filter $item.exe -Recurse -File | Sort-Object {$_.FullName.Length} | Select-Object -First 1
        $source="https://raw.githubusercontent.com/$($item.repo)/$($item.version)"
        Get-Package "$source/$($item.license)" "$dir/LICENSE-upstream.txt"
        if($id -eq 'trace'){
            Get-Package "https://codeload.github.com/$($item.repo)/zip/refs/tags/$($item.version)" "$dir/TRACE-source.zip"
        }
        if($id -in 'aleapp','ileapp','agentdfir'){
            $src=Get-Source $id $item.repo "refs/tags/$($item.version)"
            foreach($f in 'LICENSES','THIRD_PARTY_NOTICES'){
                if(Test-Path "$src/$f"){Copy-Item -LiteralPath "$src/$f" -Destination "$dir/upstream-$f" -Recurse}
            }
        }
        Register-Tool $id $exe.FullName $item.version $item.release $item.sha256
    }
    Get-Package 'https://download.ericzimmermanstools.com/EvtxECmd.zip' "$Temp/evt.zip" 'F2C4EF276DAC0BD6BB554475BF2A5E602A340A55BB427CF1B0407F6C24FE9D62'
    Expand-Package "$Temp/evt.zip" "$Tools/evtxecmd"
    Get-Package 'https://raw.githubusercontent.com/EricZimmerman/evtx/d1364c1e59cc124d24643106cae7615476946372/LICENSE' "$Tools/evtxecmd/LICENSE.txt"
    Register-Tool evtxecmd "$Tools/evtxecmd/EvtxeCmd/EvtxECmd.exe" '2026.12.0' 0 '' $false
    Get-Package 'https://download.ericzimmermanstools.com/net/TimelineExplorer.zip' "$Temp/timeline.zip" '2BF8C834C815ADCC0A56D840CDA765171D606A77F06CE6605A5579EDD4F19BCA'
    Expand-Package "$Temp/timeline.zip" "$Tools/timeline"
    Register-Tool timeline "$Tools/timeline/TimelineExplorer/TimelineExplorer.exe" '2026.11.0' 0 '' $false
}
if($Group -eq 'agents'){
    $ref='1320ee3407392681c0a70c195d6dd56b0b697c72'
    $src=Get-Source doubleagent 'seanthegeek/doubleagent' $ref
    $out="$Tools/doubleagent/portable"
    New-Folder $out
    Push-Location $src
    try{
        $env:CGO_ENABLED='0'
        go build -trimpath -mod=vendor -tags 'noasm,nounsafe' -ldflags '-s -w -buildid= -X github.com/seanthegeek/doubleagent/internal/version.Version=0.0.0-1320ee3' -o "$out/doubleagent.exe" ./cmd/doubleagent
        Assert-Exit 'DoubleAgent'
        Copy-Item LICENSE,THIRD_PARTY_NOTICES.txt $out
    }finally{Pop-Location}
    Register-Tool doubleagent "$out/doubleagent.exe" 'build 1320ee3' 0 $ref
    $dir="$Tools/rea/portable"
    New-Folder $dir
    Get-Package 'https://nodejs.org/dist/v24.24.0/node-v24.24.0-win-x64.zip' "$Temp/node.zip" '97cde0e6f2bfc44422cdb37ea507ca06f257b8bd70852ee532d44684e46561fc'
    Expand-Package "$Temp/node.zip" "$Tools/rea/runtime"
    $node="$Tools/rea/runtime/node-v24.24.0-win-x64/node.exe"
    (Get-FileHash $node).Hash.ToLowerInvariant() | Set-Content "$Tools/rea/runtime/verified.sha256" -NoNewline -Encoding ascii
    Copy-Item "$PSScriptRoot/rea/*.json" $dir
    Push-Location $dir
    try{
        & $node "$Tools/rea/runtime/node-v24.24.0-win-x64/node_modules/npm/bin/npm-cli.js" ci --ignore-scripts --no-audit --no-fund
        Assert-Exit 'REA package installation'
    }finally{Pop-Location}
    $ref='rea-agents-7.2.0'
    Get-Package "https://raw.githubusercontent.com/morluto/rea/$ref/LICENSE" "$dir/LICENSE-REA"
    Register-Tool rea "$dir/node_modules/rea-agents/scripts/rea.mjs" $ref 485719597 $ref
}
if($Group -eq 'python'){
    $py="$Tools/python"
    Get-Package 'https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip' "$Temp/python.zip" '4ACBED6DD1C744B0376E3B1CF57CE906F9DC9E95E68824584C8099A63025A3C3'
    Expand-Package "$Temp/python.zip" $py
    $lib="$py/packages"
    Add-Content "$py/python312._pth" 'packages' -Encoding ascii
    $deps=@()
    foreach($p in @(
        @('ccl_chromium_reader','ba41fda2cb9332bf4d94fd96294b3e4b34f2d9ec'),
        @('ccl_mozilla_reader','eb5053dfdbacf72bdce966654f53d24c6a01db85'),
        @('ccl_simplesnappy','3d085230baa8c46cf2090ebba29bf6e8eab31087'),
        @('mister-skinnylegs','482e7b37c6f8ac4fcf44e4046d00c9e4571f304f'))){
        $deps+=Get-Source $p[0] "cclgroupltd/$($p[0])" $p[1]
    }
    python -m pip install --disable-pip-version-check --no-compile --only-binary=:all: --target $lib -r "$PSScriptRoot/python.txt"
    Assert-Exit 'model packages'
    python -m pip install --disable-pip-version-check --no-compile --no-deps --target $lib @deps 'Brotli==1.2.1' 'lz4==4.3.3' 'zstd==1.5.7.2'
    Assert-Exit 'CCL packages'
    foreach($row in @(
       @('picklescan','picklescan.cli','main','v1.0.5',347469029),
       @('fickling','fickling.__main__','main','v0.1.13',433347505),
       @('agenttrace','agenttrace.cli','main','v0.1.0',380766914),
       @('modelaudit','modelaudit.__main__','_run','v0.3.3',488166442),
       @('mister','mister_skinnylegs','cli','v0.0.18',0))){
        $id=$row[0];New-Folder "$Tools/$id"
        $path="$Tools/$id/entry.py"
        ("from {0} import {1}" -f $row[1],$row[2]),("raise SystemExit({0}())" -f $row[2]) | Set-Content $path -Encoding ascii
        Register-Tool $id $path $row[3] $row[4] $row[3] ($id -ne 'mister')
    }
    foreach($p in @(
      @('heap','jihunjoun/ChatGPT-V8-Heap-Forensics','68a0f09049c0fd05bde37966a5584476795cfe99','tool/heap_forensics.py'),
      @('llm','SiteQ8/LLM-DFIR','a624c322a1ff3b20c9c900bcc83c5661e46a02b0','scripts/llm_triage.py'))){
        $dir="$Tools/$($p[0])"
        New-Folder $dir
        $uri="https://raw.githubusercontent.com/$($p[1])/$($p[2])"
        $path="$dir/$(Split-Path $p[3] -Leaf)"
        Get-Package "$uri/$($p[3])" $path
        Get-Package "$uri/LICENSE" "$dir/LICENSE.txt"
        Register-Tool $p[0] $path $p[2].Substring(0,7) 0 $p[2] $false
    }
    (Get-FileHash "$py/python.exe").Hash.ToLowerInvariant()|Set-Content "$py/verified.sha256" -NoNewline -Encoding ascii
    & "$py/python.exe" -I -B -X utf8 -c "import agenttrace, fickling, picklescan, mister_skinnylegs, modelaudit, ccl_chromium_reader, ccl_mozilla_reader"
    Assert-Exit 'portable Python import'
}
if ($Group -eq "extras"){. "$PSScriptRoot/extras.ps1"}
