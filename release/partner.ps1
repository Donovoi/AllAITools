# Runs on an ephemeral Windows VM only. No partner installer enters an artifact.
param([Parameter(Mandatory)][ValidateSet('wireshark','ftk','autopsy')]$Tool,[string]$VerifiedSetup)
$ErrorActionPreference='Stop'
if($env:RUNNER_ENVIRONMENT -ne 'github-hosted'){ throw 'Use a GitHub-hosted test VM.' }
$base='D:\vendor'
New-Item -ItemType Directory -Path $base -Force | Out-Null
function Get-Verified($url,$name,$hash){
    $dest="$base\$name"
    curl.exe --proto '=https' --proto-redir '=https' -fsSL --retry 3 --max-time 420 $url -o $dest
    if($LASTEXITCODE -or (Get-FileHash $dest).Hash -ne $hash){throw "Unverified installer $name"}
    $dest
}
function Expand-Vendor($path){
    7z x $path "-o$base\files" -y -bso0
    if($LASTEXITCODE){throw 'Archive extraction failed'}
}
$arguments=@()
switch($Tool){
    'wireshark' {
        $installer=Get-Verified 'https://www.wireshark.org/download/win64/all-versions/Wireshark-5.0.1-x64.exe' 'wire.exe' '7663C5EE8E7D3B4155FF165916C7948866D7D5743CB76A962E9640171776F56B'
        Expand-Vendor $installer
        $name='Wireshark.exe'
        $cap="$base\empty.pcap"
        [IO.File]::WriteAllBytes($cap,[Convert]::FromHexString('d4c3b2a1020004000000000000000000ffff000001000000'))
        $arguments=@('-n','-r',$cap)
    }
    'ftk' {
        if($VerifiedSetup){
            $setup=$VerifiedSetup
        }else{
            $zip=Get-Verified 'https://d1kpmuwb7gvu1i.cloudfront.net/8.3/Imager/Exterro_FTK_Imager_8.3.1.6.zip' 'ftk.zip' '32A465DF6CDA35D4D44E1985ED6B9BBD2F956116B3F365909D1A86931B3AA729'
            Expand-Vendor $zip
            $setup="$base\files\Exterro_FTK_Imager_(x64).exe"
        }
        $sig=Get-AuthenticodeSignature -LiteralPath $setup
        if($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'ACCESSDATA|Exterro'){throw "FTK publisher validation failed $($sig.Status)"}
        $line='/s /a /v"/qn TARGETDIR=\"D:\vendor\ftk\" /l*v \"D:\vendor\ftk-msi.log\""'
        $setupRun=Start-Process -WindowStyle Hidden -FilePath $setup -WorkingDirectory (Split-Path -LiteralPath $setup) -ArgumentList $line -Wait -PassThru
        if($setupRun.ExitCode){throw "FTK extraction code $($setupRun.ExitCode)"}
        $name='FTK Imager.exe'
    }
    'autopsy' {
        $pkg=Get-Content "$PSScriptRoot/windows.json" -Raw | ConvertFrom-Json |Where-Object id -eq 'autopsy'
        $msi=Get-Verified $pkg.url 'autopsy.msi' $pkg.sha256
        $install=Start-Process -FilePath msiexec.exe -ArgumentList "/a $msi /qn /norestart TARGETDIR=$base\autopsy /l*v $base\autopsy.log" -WindowStyle Hidden -Wait -PassThru
        if($install.ExitCode){throw "Autopsy extraction code $($install.ExitCode)"}
        $name='autopsy64.exe'
    }
}
$exe=Get-ChildItem -LiteralPath $base -File -Filter $name -Recurse | Select-Object -First 1
if(!$exe){throw "$name missing"}
Write-Host "Verified $Tool. $($exe.Name) $($exe.VersionInfo.FileVersion) SHA256 $((Get-FileHash -LiteralPath $exe.FullName).Hash)"
$info=[Diagnostics.ProcessStartInfo]::new($exe.FullName)
$info.UseShellExecute=$false
$info.WorkingDirectory=$base
foreach($arg in $arguments){$info.ArgumentList.Add($arg)}
$app=[Diagnostics.Process]::Start($info)
$deadline=(Get-Date).AddSeconds(90)
do {
    Start-Sleep -Seconds 3
    $app.Refresh()
    $windows=Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -and ($_.Id -eq $app.Id -or $_.Name -match 'autopsy|wireshark|FTK Imager' -or $_.MainWindowTitle -match 'autopsy') }
    if($windows){$windows|ForEach-Object {Write-Host "Window $($_.Name) $($_.MainWindowTitle)" }}
    if($windows -and (Get-Date) -gt $deadline.AddSeconds(-65)){ break }
    if($app.HasExited -and !$windows){ throw "Exited during startup with $($app.ExitCode)" }
}while((Get-Date) -lt $deadline)
if(!$windows){throw 'No visible application window detected in this VM'}
if(($windows.MainWindowTitle -join ' ') -match 'error|failed|cannot|fatal|unable|missing'){throw 'Application displayed an error'}
Write-Host "VM_LAUNCH $Tool PASSED"
