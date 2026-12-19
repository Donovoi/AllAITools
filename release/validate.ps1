param([Parameter(Mandatory)][string]$Root,[Parameter(Mandatory)][string]$Harness)
$ErrorActionPreference='Stop'
if($env:RUNNER_ENVIRONMENT -ne 'github-hosted'){throw 'Disposable Windows VM required'}
$env:AAT_TEST_ROOT=$Root
$env:PYTHONUTF8='1'
$sample="$Root\Synthetic input"
& "$PSScriptRoot/fixtures.ps1" -Root $Root
Copy-Item -LiteralPath "$Root\AllAITools.exe" -Destination "$sample\sample.exe"
# Keep the live-collection smoke test in a synthetic user home.
$fake="$sample\profile\Users\Test"
function Test-Window([string]$Name,[string]$Program,[string[]]$Params=@()){
    $start=[Diagnostics.ProcessStartInfo]::new($Program)
    $start.UseShellExecute=$false
    $start.WorkingDirectory=$sample
    foreach($param in $Params){$start.ArgumentList.Add($param)}
    $app=[Diagnostics.Process]::Start($start)
    $end=(Get-Date).AddSeconds(46)
    do {
        Start-Sleep 2
        $app.Refresh()
        if ($app.HasExited){return "exit $($app.ExitCode)"}
        if ($app.MainWindowHandle -and $app.MainWindowTitle){
            Start-Sleep 3
            $app.Refresh()
            $title=$app.MainWindowTitle
            if ($title -and $title -notmatch 'failed|error|fatal|unhandled|cannot' -and !$app.HasExited){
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
Write-Host "WINDOW launcher $gui"
foreach($id in 'sqlite','timeline'){
    $entry=Get-Content "$Root\Tools\$id\active.json" -Raw |ConvertFrom-Json
    $params=@()
    if($id -eq 'sqlite'){$params=@('-R',"$sample\chrome\History")}
    $state=Test-Window $id (Join-Path $Root $entry.exe) $params
    Write-Host "WINDOW $id $state"
    $state |Set-Content "$sample\$id.window"
}
$env:HOME=$fake
$env:USERPROFILE=$fake
$env:APPDATA="$fake\AppData\Roaming"
$env:LOCALAPPDATA="$fake\AppData\Local"
$env:TEMP="$fake\tmp"
$env:TMP=$env:TEMP
New-Item -ItemType Directory -Path $env:APPDATA,$env:LOCALAPPDATA,$env:TEMP -Force | Out-Null
& $Harness vm::matrix --ignored --exact --nocapture
if($LASTEXITCODE -or !($gui -like 'open AllAITools*') -or !(Test-Path "$Root\vm.json")){throw 'VM checks failed'}
