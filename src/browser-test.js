const vm=require('node:vm'),fs=require('node:fs'),assert=require('node:assert/strict');
const manifest=require('../extension/manifest.json');
const id=require('node:crypto').createHash('sha256').update(Buffer.from(manifest.key,'base64')).digest('hex')
 .slice(0,32).split('').map(x=>String.fromCharCode(97+parseInt(x,16))).join('');
assert(fs.readFileSync(__dirname+'/Browser.cs','utf8').includes(id));
const items=[{id:1,paused:false,bytesReceived:10},{id:2,paused:true,bytesReceived:5}];
let memory={},reply,disconnect,message;
const chrome={
  storage:{local:{get:async()=>memory,set:async v=>memory=v}},
  downloads:{search:async()=>items,pause:async id=>items[id-1].paused=true,resume:async id=>items[id-1].paused=false},
  alarms:{create(){},onAlarm:{addListener(){}}},
  runtime:{connectNative:()=>({onMessage:{addListener:f=>reply=f},onDisconnect:{addListener:f=>disconnect=f},postMessage:m=>message=m})}
};
const world=vm.createContext({chrome,navigator:{brave:{}},setInterval(){},console});
vm.runInContext(fs.readFileSync(__dirname+'/../extension/worker.js','utf8'),world);
const tick=()=>new Promise(resolve=>setImmediate(resolve));
(async()=>{
  await tick();reply({gaming:true});await world.sample();
  assert.equal(message,'Brave|0|0|1');assert.equal(items[0].paused,true);
  reply({gaming:false});await world.sample();assert.equal(items[0].paused,false);
  reply({gaming:true});await world.sample();disconnect();await tick();
  assert.equal(items[0].paused,false);assert.equal(items[1].paused,true);
  world.connect();await tick();
  chrome.downloads.pause=async id=>{items[id-1].paused=true;disconnect();};
  reply({gaming:true});await world.sample();await tick();
  assert.equal(items[0].paused,false,'disconnect during pause must trigger immediate reconciliation');
  assert.equal(items[1].paused,true,'user pause must be preserved');
  assert.equal(memory.owned.length,0);
  reply({gaming:true});await world.sample();
  assert.equal(items[0].paused,false,'ignore stale messages');
  console.log('OK browser pause, restore, disconnect and user-owned pause');
})().catch(e=>{console.error(e);process.exitCode=1});
