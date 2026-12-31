// A stand-in for OP.GG with the answers in tests/opgg/e2e.json, so e2e and game don't depend on how it's doing today.
// RECORD=1 asks the real one instead and saves what it says; to start over, delete the file first.
const http=require('http'),fs=require('fs'),path=require('path');
const FILE=path.resolve(__dirname,'../../tests/opgg/e2e.json'),record=!!process.env.RECORD,asked=[],unknown=[];
let all=0,saved={};try{saved=JSON.parse(fs.readFileSync(FILE,'utf8'))}catch{}
// The fields asked for are part of the question: with others, a saved answer doesn't have them.
const question=p=>{const{client_app,...args}=p.arguments;return p.name+' '+JSON.stringify(args)};
// The same question about someone else. Which matchups are looked up ahead depends on the timing, so one that isn't saved is no
// mistake: it's answered as when OP.GG is down. Asking in another way is: the saved answers are for what Locket used to ask.
const kind=k=>k.replace(/"(\w*champion|\w*position|tier)":"[^"]*"/g,'"$1"'),kinds=()=>Object.keys(saved).map(kind);
const real=async b=>{const r=await fetch('https://mcp-api.op.gg/mcp',{method:'POST',headers:{'content-type':'application/json',accept:'application/json, text/event-stream'},body:b,signal:AbortSignal.timeout(15000)}),v=await r.json();
  return v.error?{error:v.error.message}:{text:v.result.content[0].text,...(v.result.isError?{isError:true}:{})}};
const srv=http.createServer((q,r)=>{let b='';q.on('data',d=>b+=d).on('end',async()=>{
  const J=(o,c=200)=>{r.writeHead(c,{'content-type':'application/json'});r.end(JSON.stringify(o))};
  if(q.url=='/_asked')return J({asked,unknown,all});
  // Our own cache, for whom LOCKET_SHARED_URL is set: only today's file of everything, when there is one (all.txt here, by run.js).
  if(q.method=='GET'){let f;if(q.url=='/v1/all')try{f=fs.readFileSync('all.txt');all++}catch{}r.writeHead(f?200:503,{etag:'W/"e2e"','x-locket-age':'60'});return r.end(f)}
  const m=JSON.parse(b);if(m.method!='tools/call')return J({jsonrpc:'2.0',id:1,result:{}});
  const k=question(m.params);asked.push(k);
  if(record)try{saved[k]=await real(b);fs.writeFileSync(FILE,JSON.stringify(Object.fromEntries(Object.entries(saved).sort(([a],[b])=>a<b?-1:1)),null,1)+'\n')}catch(e){console.log('not recorded:',k,e.message);return J({},503)}
  const a=saved[k];if(!a){kinds().includes(kind(k))?console.log('not saved, answered as if OP.GG is down:',k):unknown.push(k);return J({},503)}
  J({jsonrpc:'2.0',id:1,...(a.error?{error:{message:a.error}}:{result:{content:[{type:'text',text:a.text}],isError:!!a.isError}})})})});
srv.listen(0,'127.0.0.1',()=>fs.writeFileSync('opgg-port.txt',''+srv.address().port));
