// Only counters cross the native messaging pipe. Keep ownership per browser profile.
let port, pending=false, busy=false, lastReply=0, gaming=false, previous=new Map(), lastTime=0;
const app=navigator.brave?'Brave':'Chrome';
async function sample(){
  if(busy){pending=true;return;}
  busy=true;
  try{
    const now=Date.now();
    const protect=()=>port && gaming && Date.now()>=lastReply && Date.now()-lastReply<6500;
    const items=await chrome.downloads.search({state:'in_progress'});
    const {owned=[]}=await chrome.storage.local.get('owned');
    const keep=[], next=new Map();
    let delta=0, active=0;
    for(const item of items){
      const id=item.id, n=item.bytesReceived;
      if(previous.has(id))delta+=Math.max(0,n-previous.get(id));
      next.set(id,n);
      if(item.paused){
        if(!owned.includes(id))continue;
        if(protect())keep.push(id);
        else try{await chrome.downloads.resume(id);}catch{keep.push(id);}
      }else if(protect()){
        try{await chrome.downloads.pause(id);keep.push(id);}catch{active++;}
      }else active++;
    }
    if(owned.join()!=keep.join())await chrome.storage.local.set({owned:keep});
    const kbps=lastTime?Math.round(delta*8/Math.max(1,now-lastTime)):0;
    previous=next;lastTime=now;
    if(port)port.postMessage([app,kbps,active,keep.length].join('|'));
  }finally{busy=false;if(pending){pending=false;poll();}}
}
function poll(){sample().catch(console.warn);}
function connect(){
  if(port)return;
  const p=port=chrome.runtime.connectNative('com.nyor.downloads');
  p.onMessage.addListener(m=>{if(p!==port)return;const was=gaming;lastReply=Date.now();gaming=m?.gaming===true;if(was&&!gaming&&busy)pending=true;});
  p.onDisconnect.addListener(()=>{void chrome.runtime.lastError;if(p!==port)return;port=null;gaming=false;poll();});
  poll();
}
chrome.alarms.onAlarm.addListener(connect);
chrome.alarms.create('reconnect',{periodInMinutes:1});
setInterval(poll,2000);
connect();
