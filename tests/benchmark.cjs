const fs = require("node:fs");
const path = require("node:path");
const { spawn, execFileSync } = require("node:child_process");
const readline = require("node:readline");
const assert = require("node:assert/strict");
const mode = process.argv[2];
const cwd = mode === "python" ? path.resolve("upstream") : process.cwd();
const runtime = mode === "python" ? path.join(process.env.USERPROFILE,"AppData","Local","Fenn","runtimes","python","python.exe")
  : path.resolve("target/release/fenn-quran.exe");
const data = fs.mkdtempSync(path.resolve("benchmark-data-"));
fs.cpSync(path.resolve("benchmark-cache"), path.join(data,"cache"),{recursive:true});
fs.writeFileSync(path.join(data,"settings.json"),JSON.stringify({
  arabic_size:1, spacing:2, show_translation:true, translations:["en.sahih"],
  reciter:"ea:Yasser_Ad-Dussary_128kbps", arabic_font:"Sakkal Majalla",
  volume:0, cache:true, taskbar:true, notch:true, continuous:false
}));
const child=spawn(runtime, mode==="python"?["main.py"]:[], {cwd,windowsHide:true,stdio:["pipe","pipe","pipe"],
  env:{...process.env,FENN_PLUGIN_ID:"quran",FENN_DATA_DIR:data,PYTHONIOENCODING:"utf-8",PYTHONDONTWRITEBYTECODE:"1"}});
const frames=[];
const errors=[];
child.stderr.on("data",s=>errors.push(String(s)));
readline.createInterface({input:child.stdout}).on("line",line=>{try{frames.push(JSON.parse(line));} catch{}});
function send(message) { child.stdin.write(JSON.stringify(message)+"\n"); }
function click(id) {send({type:"event",id,kind:"click"});}
const wait=(ms)=>new Promise(resolve=>setTimeout(resolve,ms));
async function until(check, label, timeout=35000) {
  const end=Date.now()+timeout;
  while (Date.now()<end) { if(child.exitCode!==null) throw new Error("Exited before "+label+": "+errors.join("")); if(check()) return; await wait(50); }
  throw new Error(label+" missing: "+errors.join(""));
}
function has(node,predicate) {
  if(!node||typeof node!=="object") return false;
  if(predicate(node)) return true;
  return Object.values(node).some(v=>has(v,predicate));
}
function sample() {
  const code=`$p=Get-Process -Id ${child.pid} -ErrorAction Stop; $c=@(Get-CimInstance Win32_Process -Filter 'ParentProcessId=${child.pid}' | Where-Object {$_} | ForEach-Object {Get-Process -Id $_.ProcessId}); [pscustomobject]@{ram=[math]::Round($p.WorkingSet64/1MB,2);private=[math]::Round($p.PrivateMemorySize64/1MB,2);children=@($c|ForEach-Object{[pscustomobject]@{name=$_.Name;ram=[math]::Round($_.WorkingSet64/1MB,2)}})} | ConvertTo-Json -Depth 5 -Compress`;
  return JSON.parse(execFileSync("powershell.exe",["-NoProfile","-Command",code],{encoding:"utf8"}).trim());
}
async function main() {
  const result={mode,state:{}};
  send({type:"hello",protocol:1,fenn_version:"0.7.0",plugin_id:"quran",data_dir:data,taskbar:true,theme:{dark:true,accent:"#7c5cff"}});
  send({type:"layout",target:"tile",size:"wide",width:104,height:36});
  await until(()=>frames.some(f=>f.type==="tile"),"idle frame");
  await wait(1250);
  result.state.idle = sample();
  send({type:"page_open"});
  click("go:2:255");
  await until(()=>frames.some(f=>f.type==="page" && has(f,n=>n.id==="play:2:255") && has(f,n=>n.type==="image" && n.base64)
    && has(f,n=>typeof n.text==="string" && /Ever-Living|Sustainer/i.test(n.text))),"cached reader with rendered Arabic and English");
  await wait(700);
  result.state.reader = sample();
  assert.ok(frames.some(f=>f.type==="bar"));
  process.stdout.write(JSON.stringify(result)+"\n");
  click("playfrom:2:255");
  try {
    click("nav:listen");
    await until(()=>frames.some(f=>f.type==="page"
      && has(f,n=>typeof n.text==="string" && /(^|[^\d])0:0[1-9]/.test(n.text)))
      && frames.some(f=>f.type==="bar" && /Playing/.test(f.tooltip ?? "")),"stream progressing",25000);
    result.state.playback=sample();
    click("pl:stop");
  } catch(error) {
    result.playbackNote=error.message;
    result.lastBar=frames.filter(f=>f.type==="bar").at(-1)?.tooltip;
    const seen=[];
    has(frames.filter(f=>f.type==="page").at(-1),n=>{if(typeof n.text==="string" && /load|could|stream|connect|MCI|progress|Playback|offline|HTTP|invalid/i.test(n.text)) seen.push(n.text);return false;});
    result.playbackDetails=seen;
  }
  fs.writeFileSync(path.resolve("benchmark-"+mode+".json"),JSON.stringify(result,null,2)+"\n");
  console.log(JSON.stringify(result,null,2));
}
main().catch(e=>{console.error(e.message);process.exitCode=1;}).finally(()=>{send({type:"shutdown"});child.stdin.end();setTimeout(()=>{if(child.exitCode===null)child.kill();},2000).unref();});
