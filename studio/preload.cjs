'use strict';
const {contextBridge, ipcRenderer}=require('electron');
const api={mac:process.platform==='darwin'};
// Only a real activation of the visible picker may arm discovery. Keep
// the single-use token in the isolated preload, outside the page's JS.
let pickerClick;
window.addEventListener('click',event=>{
  if(!event.isTrusted||event.target?.id!=='midiSetup'||!event.target.getClientRects().length)return;
  const token=pickerClick={};
  setTimeout(()=>{if(pickerClick===token)pickerClick=null;},0);
},true);
api.midiDiscovery=async enabled=>{
  if(enabled===true&&!pickerClick)throw new Error('Open the MIDI input picker first.');
  pickerClick=null;
  const result=await ipcRenderer.invoke('studio','midiDiscovery',enabled===true);
  if(!result.ok)throw new Error(result.error);
};
for(const name of ['appearance','history','restore','browse','select','language','copy','sample','init','create','choose','convert','rescan','export','archive','files','show','recover',
  'projectFolder','parentFolder','openGuideLink','clear','listen','guide','font','repair','historyPreview','printPreview','edit','previewEdit','editEvents','partView','ensemble','scoreSettings','markingPreviews']){
  api[name==='font'?'loadSoundfont':name]=async (...args)=>{
    const result=await ipcRenderer.invoke('studio',name,...args);
    if(!result.ok)throw new Error(result.error);
    return result.value;
  };
}
api.subscribe=listener=>{
  ipcRenderer.on('studio:state',(_event,type,data)=>listener(type,data));
};
contextBridge.exposeInMainWorld('studio',api);
