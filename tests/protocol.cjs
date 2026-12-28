const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const assert = require("node:assert/strict");
const {spawn} = require("node:child_process");
const readline = require("node:readline");
const crypto = require("node:crypto");

const legacyReciter = "ea:Yasser_Ad-Dussary_128kbps";
const qulReciter = "qul:yasser-al-dosari";
const dir = fs.mkdtempSync(path.join(os.tmpdir(),"quran-protocol-"));
const cache = path.join(dir,"cache");
fs.mkdirSync(cache);
function seed(key, data) {
    fs.writeFileSync(path.join(cache,crypto.createHash("sha1").update(key).digest("hex").slice(0,24)+".json"),JSON.stringify(data));
}
// These synthetic strings verify protocol behavior and Arabic shaping without
// bundling verses, translations, public provider data, or any user library.
seed("surahs:v1",Array.from({length:114},(_,i)=>({n:i+1,ar:"اختبار",en:i===0?"Sample chapter":`Chapter ${i+1}`,meaning:"Fixture",place:"Meccan",ayahs:20})));
seed("text:1:v1",{ayahs:Array(20).fill("اختبار العرض"),sajda:[],source:"Fixture"});
seed("tr:en.sahih:1:v1",Array(20).fill("Test translation"));
seed("text:2:v1",{ayahs:Array(20).fill("اختبار العرض"),sajda:[],source:"Fixture"});
seed("tr:en.sahih:2:v1",Array(20).fill("Second translation"));
// Playback stops at "audio unavailable", so these checks need no sound device or network.
seed("au:ar.alafasy:1:v1",Array(20).fill([]));
seed("au:ar.alafasy:2:v1",Array(20).fill([]));
seed("aq-reciters:v1",[{id:"aq:ar.alafasy",name:"Test reciter",lang:"ar",kind:"recitation"}]);
seed("qc-reciters:v1",[]);
seed("ea-list:v1",{counts:Array(114).fill(20),reciters:{}});
seed("tr-editions:v1",[{id:"en.sahih",name:"Test English",lang:"en"}]);
seed("qe-editions:v1",[]);
fs.writeFileSync(path.join(dir,"settings.json"),JSON.stringify({arabic_font:"Sakkal Majalla",volume:0,
    reciter:legacyReciter,fav_reciters:[legacyReciter,qulReciter],cache:true,show_translation:true,translations:["en.sahih"],taskbar:true}));
fs.writeFileSync(path.join(dir,"library.json"),JSON.stringify({last_read:[1,11],
    bookmarks:{"1:11":{note:"An existing note",t:1}},fav_surahs:[1],
    session:{s:1,a:11,reciter:legacyReciter,t:1}}));

const child=spawn(path.resolve("target/release/fenn-quran.exe"),[],{windowsHide:true,
    env:{...process.env,FENN_DATA_DIR:dir},stdio:["pipe","pipe","pipe"]});
const frames=[];
const diagnostics=[];
child.stderr.on("data",data=>diagnostics.push(String(data)));
readline.createInterface({input:child.stdout}).on("line",line=>frames.push(JSON.parse(line)));
function send(frame){child.stdin.write(JSON.stringify(frame)+"\n");}
function act(id,kind="click",value){send({type:"event",id,kind,value});}
function has(node,match){return !!node&&typeof node==="object"&&(match(node)||Object.values(node).some(value=>has(value,match)));}
function latest(type){return frames.filter(frame=>frame.type===type).at(-1);}
async function expect(fn,label){
    for(let i=0;i<100;i++){if(fn())return;await new Promise(r=>setTimeout(r,40));}
    throw new Error(label+"\n"+diagnostics.join(""));
}
async function main(){
    send({type:"hello",taskbar:true,theme:{dark:true,accent:"#7C5CFF"}});
    await expect(()=>latest("tile")&&latest("preview")&&latest("popup"),"surfaces missing");
    send({type:"page_open"});
    await expect(()=>has(latest("page"),n=>n.id==="qs:1")&&has(latest("page"),n=>n.id==="fs:1"),"Home controls are missing");
    for(const [width,height,match] of [
        [104,104,n=>n.id==="tile:read"&&n.width===0],
        [248,36,n=>n.icon==="book-open-text"&&n.size===28],
        [248,144,n=>n.id==="resume"&&n.label==="Resume"],
    ]){
        send({type:"layout",target:"tile",width,height});
        await expect(()=>has(latest("tile"),match),"tile did not adapt to "+width+"x"+height);
    }
    assert.ok(has(latest("preview"),n=>n.type==="spacer"&&n.size===40));
    assert.ok(has(latest("popup"),n=>n.id==="bar:open"&&n.label==="Open Quran"));
    send({type:"theme",dark:false,accent:"#1A7F64"});
    await expect(()=>has(latest("page"),n=>n.type==="circle"&&n.fill==="#1A7F642E")||
        has(latest("page"),n=>n.type==="circle"&&n.fill==="#1A7F6424"),"light theme accent did not reach Home");
    send({type:"theme",dark:true,accent:"#7C5CFF"});
    act("qs:1");
    await expect(()=>has(latest("page"),n=>n.id==="play:1:1"),"Quick open failed");
    act("page:next");
    await expect(()=>has(latest("page"),n=>n.id==="play:1:11")&&has(latest("page"),n=>n.text==="Test translation"),
        "reader did not decode legacy cached Arabic and translation");
    assert.ok(has(latest("page"),n=>n.type==="image"||n.text==="اختبار العرض"));
    act("page:prev");
    await expect(()=>has(latest("page"),n=>n.id==="play:1:1"),"Previous ayah page failed");
    act("keys","key",{key:"B"});
    await expect(()=>has(latest("page"),n=>n.id==="note:1:1"),"Reader keyboard bookmark action failed");
    act("keys","key",{key:"B"});
    await expect(()=>!has(latest("page"),n=>n.id==="note:1:1"),"Reader keyboard bookmark removal failed");
    act("page:next");
    await expect(()=>has(latest("page"),n=>n.id==="note:1:11"),"Next ayah page failed");
    act("note:1:11");
    await expect(()=>has(latest("page"),n=>n.id==="note:text"&&n.value==="An existing note"),"old note not preserved");
    act("note:text","submit","Updated note");
    await expect(()=>has(latest("page"),n=>n.text==="Note: Updated note"),"note did not save");
    act("nav:bookmarks");
    await expect(()=>has(latest("page"),n=>n.subtitle==="Note: Updated note"),"bookmark screen missing saved note");
    act("nav:history");
    await expect(()=>has(latest("page"),n=>n.text==="Recently read"),"History is missing reading activity");
    act("nav:translations");
    await expect(()=>has(latest("page"),n=>n.id==="tr:en.sahih"&&n.value===true),"Translation toggle missing");
    act("nav:search");
    act("q","change","1:11");
    await expect(()=>has(latest("page"),n=>n.id==="go:1:11"),"Search did not resolve an ayah reference");
    act("nav:reciters");
    await expect(()=>has(latest("page"),n=>n.id==="rec:"+qulReciter&&n.selected),"QUL reciter did not replace saved EveryAyah selection");
    assert.equal(has(latest("page"),n=>n.id==="rec:"+legacyReciter),false);
    act("nav:settings");
    act("set:taskbar","change",false);
    await expect(()=>latest("bar").segments.length===0,"taskbar switch did not clear item");
    act("set:taskbar","change",true);
    await expect(()=>latest("bar").segments.length===1,"taskbar switch did not restore item");
    send({type:"hotkey"});
    await expect(()=>latest("show"),"host shortcut did not open plugin");
    const saved=JSON.parse(fs.readFileSync(path.join(dir,"library.json")));
    assert.equal(saved.bookmarks["1:11"].note,"Updated note");
    assert.deepEqual(saved.fav_surahs,[1]);
    assert.deepEqual(saved.last_read,[1,11]);
    assert.equal(saved.session.reciter,qulReciter);
    const settings=JSON.parse(fs.readFileSync(path.join(dir,"settings.json")));
    assert.equal(settings.reciter,qulReciter);
    assert.deepEqual(settings.fav_reciters,[qulReciter]);
    const reciter=()=>JSON.parse(fs.readFileSync(path.join(dir,"settings.json"))).reciter;
    act("nav:reciters");
    act("rec:aq:ar.alafasy");
    await expect(()=>reciter()==="aq:ar.alafasy","reciter choice was not saved");
    act("resume");
    await expect(()=>latest("badge").badge?.label==="1:11","Resume did not start the last ayah");
    assert.equal(reciter(),"aq:ar.alafasy","Resume replaced the chosen reciter");
    const spoken=()=>JSON.parse(fs.readFileSync(path.join(dir,"settings.json"))).spoken;
    act("set:spoken","change",{index:1});
    await expect(()=>spoken()==="aq:ur.khan","spoken translation did not turn on");
    act("set:spoken","change",{index:0});
    await expect(()=>spoken()==="","spoken translation did not turn off");
    act("play:1:1");
    act("nav:listen");
    act("listen:more");
    act("range:to","submit","5");
    act("range:on","change",true);
    await expect(()=>has(latest("page"),n=>n.id==="range:on"&&n.value===true),"ayah range did not turn on");
    act("play:2:3");
    await expect(()=>latest("badge").badge?.label==="2:3","second surah did not start");
    await expect(()=>has(latest("page"),n=>n.id==="range:on"&&n.value===false),"ayah range carried over to another surah");
    send({type:"shutdown"});
    await expect(()=>child.exitCode===0,"unclean shutdown");
    console.log("Passed legacy cache/library import, Arabic reader, note editing, bookmarks, taskbar toggle, Fenn hotkey, reciter choice on resume, range scope and shutdown.");
}
main().catch(error=>{console.error(error.message);process.exitCode=1;})
    .finally(()=>{if(child.exitCode===null)child.kill();});
