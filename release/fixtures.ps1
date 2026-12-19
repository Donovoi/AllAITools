param([Parameter(Mandatory)][string]$Root)
$ErrorActionPreference='Stop'
if($env:RUNNER_ENVIRONMENT -ne 'github-hosted'){throw 'Requires a disposable VM'}
$work=Join-Path $Root 'Synthetic input'
New-Item -ItemType Directory -Force -Path $work,"$work\events","$work\trace","$work\profile\Users\Test\.codex\sessions","$work\chrome" | Out-Null
Push-Location $work
try {
    @'
import zipfile, sqlite3, json, struct, zlib, pathlib, plistlib
p=pathlib.Path
p('sample.txt').write_bytes(b'FORENSIC_SAMPLE\nSynthetic input\n')
p('demo.yar').write_text('rule demonstration { strings: $a="FORENSIC_SAMPLE" condition: $a }')
p('sample.pkl').write_bytes(b'\x80\x04N.')
p('data.jsonl').write_text(json.dumps(dict(event_id='sample1',kind='model_call',timestamp='2026-01-01T00:00:00Z',description='Synthetic'))+'\n')
p('profile/Users/Test/.codex/sessions/test.jsonl').write_text('{"type":"event_msg","payload":{"type":"user_message","message":"FORENSIC_SAMPLE"}}')
p('trace/manifest.json').write_text('{"artifacts":[]}')
b=bytearray(1048576)
b[510:512]=b'\x55\xaa'
b[450]=7
b[454:462]=struct.pack('<II',1,2046)
p('table.img').write_bytes(b)
m={'id':'abc','title':'VM synthetic','current_node':'a','mapping':{'a':{'id':'a','parent':None,'children':[],'message':{'id':'aa','create_time':1700000000,'author':{'role':'user'},'content':{'content_type':'text','parts':['FORENSIC_SAMPLE']}}}}}
p('conversations.json').write_text(json.dumps([m]))
with zipfile.ZipFile('demo.zip','w') as z:z.write('conversations.json')
with zipfile.ZipFile('ios.zip','w') as z:
    z.writestr('private/var/mobile/Library/Preferences/com.apple.Preferences.plist',plistlib.dumps({'DeviceName':'Synthetic'}))
    z.writestr('System/Library/CoreServices/SystemVersion.plist',plistlib.dumps({'ProductName':'iPhone OS','ProductVersion':'17.0','ProductBuildVersion':'21A329'}))
    z.writestr('private/var/mobile/Library/Preferences/com.apple.springboard.plist',plistlib.dumps({'SBIconState':'Synthetic'}))
with zipfile.ZipFile('android.zip','w') as z:
    z.writestr('system/build.prop','ro.product.brand=synthetic\nro.product.model=demo\nro.build.version.release=14\n')
    z.writestr('data/system/packages.xml','<?xml version="1.0"?><packages><package name="com.example.synthetic" codePath="/example" userId="10001"/></packages>')
def chunk(t,b):
    return struct.pack('>I',len(b))+t+b+struct.pack('>I',zlib.crc32(t+b))
p('pixel.png').write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',1,1,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(bytes([0,5,6,7])))+chunk(b'IEND',b''))
d=sqlite3.connect('chrome/History')
d.executescript("""CREATE TABLE urls(id INTEGER PRIMARY KEY,url TEXT,title TEXT,visit_count INTEGER,typed_count INTEGER,last_visit_time INTEGER,hidden INTEGER,favicon_id INTEGER);
CREATE TABLE visits(id INTEGER PRIMARY KEY,url INTEGER,visit_time INTEGER,from_visit INTEGER,transition INTEGER,segment_id INTEGER,visit_duration INTEGER,opener_visit INTEGER);
CREATE TABLE downloads(id INTEGER PRIMARY KEY,guid,current_path,target_path,start_time,received_bytes,total_bytes,state,danger_type,interrupt_reason,hash,end_time,opened,last_access_time,transient,referrer,site_url,tab_url,tab_referrer_url,http_method,mime_type,original_mime_type);
CREATE TABLE downloads_url_chains(id,chain_index,url);
INSERT INTO urls VALUES(1,'https://chatgpt.com/c/77a53196-10c1-4b85-97d8-22cadde681ab','Synthetic',1,1,13300000000000000,0,0);
INSERT INTO visits VALUES(1,1,13300000000000000,0,0,0,1,0);""")
d.close()
'@| python -
    if ($LASTEXITCODE){throw 'Fixture creation failed'}
    # Only the synthetic child heap is captured. No parent environment is inherited.
    $p=[Diagnostics.ProcessStartInfo]::new("$Root\Tools\rea\runtime\node-v24.24.0-win-x64\node.exe")
    $p.UseShellExecute=$false
    $p.Environment.Clear()
    $p.Environment['SystemRoot']=$env:SystemRoot
    $p.WorkingDirectory=$work
    $p.ArgumentList.Add('-e')
    $p.ArgumentList.Add("require('node:v8').writeHeapSnapshot('demo.heapsnapshot')")
    $n=[Diagnostics.Process]::Start($p)
    $n.WaitForExit()
    if($n.ExitCode){throw 'Heap generation failed'}
    eventcreate.exe /T INFORMATION /ID 301 /L APPLICATION /SO AllAIToolsVM /D "AllAITools synthetic timeline"
    if($LASTEXITCODE){throw 'Could not create test event'}
    wevtutil.exe epl Application "$work\events\sample.evtx" "/q:*[System[Provider[@Name='AllAIToolsVM']]]"
    if($LASTEXITCODE){throw 'Could not export test event'}
    # Hayabusa's built-in DFIR rules match event log service startup. Limit
    # the VM export to that event, leaving all other System events out.
    wevtutil.exe epl System "$work\events\startup.evtx" "/q:*[System[EventID=6005]]"
    if($LASTEXITCODE){throw 'Could not export the VM startup event'}
} finally { Pop-Location }
