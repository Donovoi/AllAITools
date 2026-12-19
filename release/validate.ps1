param([Parameter(Mandatory)][string]$Root,[Parameter(Mandatory)][string]$Harness)
$ErrorActionPreference='Stop'
if($env:RUNNER_ENVIRONMENT -ne 'github-hosted'){throw 'Disposable Windows VM required'}
$env:AAT_TEST_ROOT=$Root
$env:PYTHONUTF8='1'
$sample="$Root\Synthetic input"
& "$PSScriptRoot/fixtures.ps1" -Root $Root
Copy-Item -LiteralPath "$Root\link-probe.exe" -Destination "$sample\sample.exe"
# Keep the live-collection smoke test in a synthetic user home.
$fake="$sample\profile\Users\Test"
function Test-Window([string]$Name,[string]$Program,[string[]]$Params=@()){
    $start=[Diagnostics.ProcessStartInfo]::new($Program)
    $start.UseShellExecute=$false
    $start.WorkingDirectory=$sample
    if($Name -eq 'timeline'){
        $start.Environment['DOTNET_ROOT_X64']="$Root\Tools\dotnet"
        $start.Environment['DOTNET_ROOT']="$Root\Tools\dotnet"
    }
    foreach($param in $Params){$start.ArgumentList.Add($param)}
    $app=[Diagnostics.Process]::Start($start)
    $end=(Get-Date).AddSeconds(105)
    do {
        Start-Sleep 2
        $app.Refresh()
        if ($app.HasExited){return "exit $($app.ExitCode)"}
        if ($app.MainWindowHandle -and $app.MainWindowTitle){
            Start-Sleep 3
            $app.Refresh()
            $title=$app.MainWindowTitle
            if($Name -eq 'autopsy' -and $title -notlike 'Autopsy 4.23.1*'){continue}
            if($Name -eq 'wireshark' -and $title -notmatch 'empty\.pcap'){continue}
            if ($title -and $title -notmatch 'failed|error|fatal|unhandled|cannot|install .net' -and !$app.HasExited){
                if($Name -eq 'autopsy'){
                    $jvm=$app.Modules | Where-Object ModuleName -eq 'jvm.dll' | Select-Object -First 1
                    if(!$jvm -or !$jvm.FileName.StartsWith("$Root\Tools\autopsy\",[StringComparison]::OrdinalIgnoreCase)){
                        $app.Kill($true)
                        return 'private Java runtime missing'
                    }
                    Write-Host "Java runtime $($jvm.FileName)"
                }
                if($Name -eq 'timeline'){
                    $clr=$app.Modules | Where-Object ModuleName -eq 'coreclr.dll' | Select-Object -First 1
                    if(!$clr -or !$clr.FileName.StartsWith("$Root\Tools\dotnet\",[StringComparison]::OrdinalIgnoreCase)){
                        $app.Kill($true)
                        return 'private .NET runtime missing'
                    }
                    Write-Host "Desktop runtime $($clr.FileName)"
                }
                $null=$app.CloseMainWindow()
                if(!$app.WaitForExit(2500)){$app.Kill($true)}
                return "open $title"
            }
        }
    }while((Get-Date) -lt $end)
    if(!$app.HasExited){$app.Kill($true)}
    return 'no usable window'
}
$gui=Test-Window 'AllAITools' "$Root\AllAITools.exe"
Write-Host "::notice::WINDOW launcher $gui"
if(Test-Path "$Root\AllAITools.startup.log"){Get-Content "$Root\AllAITools.startup.log" | Select-Object -First 6}
[IO.File]::WriteAllBytes("$sample\empty.pcap",[Convert]::FromHexString('d4c3b2a1020004000000000000000000ffff000001000000'))
foreach($id in 'sqlite','timeline','autopsy','wireshark'){
    $entry=Get-Content "$Root\Tools\$id\active.json" -Raw |ConvertFrom-Json
    $params=@()
    if($id -eq 'sqlite'){$params=@('-R',"$sample\chrome\History")}
    if($id -eq 'wireshark'){$params=@('-n','-r',"$sample\empty.pcap")}
    $state=Test-Window $id (Join-Path $Root $entry.exe) $params
    Write-Host "::notice::WINDOW $id $state"
    $state |Set-Content "$sample\$id.window"
}
$env:HOME=$fake
$env:USERPROFILE=$fake
$env:APPDATA="$fake\AppData\Roaming"
$env:LOCALAPPDATA="$fake\AppData\Local"
$env:TEMP="$fake\tmp"
$env:TMP=$env:TEMP
New-Item -ItemType Directory -Path $env:APPDATA,$env:LOCALAPPDATA,$env:TEMP -Force | Out-Null
# Only Windows system directories. System Python, Node and developer SDKs must
# not be needed by a portable tool.
$env:PATH="$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\WindowsPowerShell\v1.0"
& $Harness vm::matrix --ignored --exact --nocapture
if($LASTEXITCODE -or !($gui -like 'open AllAITools*') -or !(Test-Path "$Root\vm.json")){throw 'VM checks failed'}
& "$Root\Tools\rea\runtime\node-v24.24.0-win-x64\node.exe" "$PSScriptRoot\check-mcp.mjs" $Root
if($LASTEXITCODE){throw 'MCP checks failed'}
$results=Get-Content "$Root\vm.json" -Raw|ConvertFrom-Json
($results|Where-Object id -eq 'rea').check='CLI strings, MCP initialization, tool discovery, archive inventory and Wireshark analysis'
$results|ConvertTo-Json|Set-Content "$Root\vm.json" -Encoding utf8NoBOM
