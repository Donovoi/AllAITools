/* CI only. Use the GUI's exported JSON exactly as a stdio client would.
   No data is sent to a model or external MCP host. */
import {spawn} from 'node:child_process';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {createInterface} from 'node:readline';
import {once} from 'node:events';
import assert from 'node:assert/strict';
const root = process.argv[2];
const {command, args, env} = JSON.parse(readFileSync(join(root, 'MCP', 'rea.json'), 'utf8')).mcpServers.rea;
const server = spawn(command,args,{cwd:root,windowsHide:true,env:{...process.env,...env},stdio:['pipe','pipe','inherit']});
const timer = setTimeout(()=>{server.kill();throw Error("REA MCP validation timed out")},90000);
const lines = createInterface({input:server.stdout, crlfDelay: Infinity})[Symbol.asyncIterator]();
let id=0;
function send(payload){server.stdin.write(JSON.stringify({jsonrpc:'2.0',...payload})+'\n')}
async function request(method,params){
    send({id:++id,method,params});
    for(;;){
        const {value,done}=await lines.next();
        assert.ok(!done,'MCP server exited before its reply');
        const reply=JSON.parse(value);
        if(reply.id!==id)continue;
        if(reply.error||reply.result?.isError) throw Error(JSON.stringify(reply).slice(0,750));
        return reply.result;
    }
}
try {
    const init = await request('initialize',{protocolVersion:'2025-06-18',capabilities:{},clientInfo:{name:'AllAITools-VM',version:'0.3.0'}});
    console.log('REA MCP server',init.serverInfo);
    send({method:'notifications/initialized'});
    const names=[];
    let cursor;
    do {
        const page=await request('tools/list',cursor?{cursor}:{});
        names.push(...page.tools.map(t=>t.name));
        cursor=page.nextCursor;
    } while(cursor);
    console.log('MCP catalog',names.join(' '));
    for(const [name,params] of [
        ['inspect_artifact',{path:join(root,'Synthetic input','demo.zip')}],
        ['inspect_pcap_client',{}],
        ['inspect_pcap_capture',{path:join(root,'Synthetic input','empty.pcap')}]
    ]){
        assert.ok(names.includes(name),name+' missing');
        const result=await request('tools/call',{name,arguments:params});
        assert.ok(result.content?.length||result.structuredContent);
        if(name==='inspect_artifact')assert.match(JSON.stringify(result),/conversations\.json/);
        console.log('MCP checked', name);
    }
} finally{
    clearTimeout(timer);
    server.stdin.end();
    if(server.exitCode===null){
        const stop=setTimeout(()=>server.kill(),3000);
        await once(server,'exit');
        clearTimeout(stop);
    }
}
