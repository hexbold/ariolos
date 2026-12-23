'use strict';
const { clipboard, app, nativeTheme, BrowserWindow, Menu, dialog, ipcMain, protocol, session:browser, shell }=require('electron');
const desktop=require('./desktop-mode.cjs').desktopMode(app);
const path=require('node:path');
const fs=require('node:fs/promises');
const {Session}=require('./session.cjs');
const {Library}=require('./library.cjs');
const library=new Library();
const project=require('./project.cjs');
const ops=require('./operations.cjs');
const engine=require('./engine.cjs');
const base='studio://app/';
const url=base+'index.html';
const resources=path.join(__dirname,'assets');
const font=path.join(resources,'MuseScore_General_HQ.sf3');
let language;
const en=()=>!(language||app.getLocale()).startsWith('de');
const T=(de,english)=>en()?english:de;
// Set by the release build, whose app contains the notices of its parts.
const released=app.isPackaged && require('./package.json').release===true;
app.setName(app.isPackaged && require('../package.json').preview?'Ariolos Studio Preview':'Ariolos Studio');
const profile=(!app.isPackaged && process.env.ARIOLOS_STUDIO_PROFILE) || path.join(app.getPath('appData'),app.getName());
require('node:fs').mkdirSync(profile,{recursive:true,mode:0o700});
app.setPath('userData',profile);
if(process.platform==='win32')app.setAppUserModelId('com.ariolos.studio');
protocol.registerSchemesAsPrivileged([{scheme:'studio',privileges:{standard:true,secure:true,supportFetchAPI:true}}]);

let win,ready=false,initial,activeTask;
const send=(event,payload)=>{if(ready && win && !win.isDestroyed())win.webContents.send('studio:state',event,payload);};
function displayPath(doc) {
  const name=doc.project?doc.directory:doc.path;
  const home=app.getPath('home');
  return name.startsWith(home+path.sep)?'~'+name.slice(home.length):name;
}
const {packPages}=require('./renderer/page-transfer.js');
let sentPages=null;
const workspace=new Session((type,data)=>{
  if(type==='open'){
    midiUntil=0;
    sentPages=null;
    data={...data,displayPath:displayPath(data)};
  }
  if(type==='ready'){
    const {pages}=data;
    data={...data,pages:packPages(sentPages,pages)};
    sentPages=pages;
  }
  send(type,data);
});
async function openSelection(target) {
  if((await fs.lstat(target)).isDirectory()){
    const marker=path.join(target,'Project.ariolos');
    try{await fs.lstat(marker);}
    catch(e){
      if(e.code!=='ENOENT')throw e;
      send('library',await library.select(target));
      return;
    }
    target=marker;
  }
  if(path.basename(target)!=='Project.ariolos')
    throw new Error(T('Öffne Project.ariolos oder nutze „Importieren“ für eine einzelne Partitur.','Open Project.ariolos or import an individual score.'));
  await workspace.open(target);
}
const pending=new Set();
// The open dialog may still refer to the previous project during a switch.
async function guideProject(directory) {
  const doc=await workspace.checkedProject();
  if(doc.directory!==directory)throw new Error(T('Das Projekt hat gewechselt.','The active project changed.'));
  return doc;
}
const guideLinks={
  codex:'https://learn.chatgpt.com/docs/quickstart',
  claude:'https://code.claude.com/docs/en/desktop-quickstart'
};

async function newProjectDialog(defaultPath) {
  const {canceled,filePath}=await dialog.showSaveDialog(win,{
    title:T('Neuen Projektordner erstellen','Create project folder'),buttonLabel:T('Erstellen','Create'),
    properties:['createDirectory','showOverwriteConfirmation'],defaultPath,
    message:T('Gib einen neuen Ordnernamen ein. Vorhandene Ordner bleiben unverändert.','Choose a new folder name. Existing folders are preserved.')
  });
  return canceled?null:filePath;
}
async function pick(type) {
  const convert=type==='import', library=type==='library';
  const properties=library?['openDirectory']:!convert && process.platform==='darwin'?['openFile','openDirectory']:['openFile'];
  const {canceled,filePaths}=await dialog.showOpenDialog(win,{
    title:convert?T('Partitur importieren','Import score'):library?T('Ordner mit Projekten auswählen','Choose a folder of projects'):T('Öffnen','Open'),
    properties, ...(library?{}:{filters:[{name:convert?'LilyPond · MIDI · MusicXML':'Ariolos',extensions:convert?['ly','midi','mid','mxl','xml','musicxml']:['ariolos']}]})
  });
  return canceled?null:filePaths[0];
}
function shortReport(result) {
  return [...(result.report||[]),...(result.warnings||[])].map(item=>typeof item==='string'?item:
    [item.code,item.message||item.what||item.detail].filter(Boolean).join(' · ')||JSON.stringify(item)).slice(0,40);
}

// Chromium asks for "midiSysex" even for requestMIDIAccess({sysex:false}). Grant
// one picker request in the focused local main frame and deny everything else.
// The renderer also rejects a MIDIAccess object with SysEx enabled.
let midiUntil=0;
function requestPermission(contents,type,answer,details){
  const picker=(type==='midi'||type==='midiSysex') && Date.now()<midiUntil &&
    !!win && !win.isDestroyed() && win.isFocused() && contents===win.webContents &&
    contents.getURL()===url && details.isMainFrame && details.requestingUrl===url &&
    !!workspace.document?.project;
  if(picker)midiUntil=0;
  answer(!!picker);
}
const commands={
  async midiDiscovery(enabled){
    midiUntil=enabled===true && workspace.document?.project ? Date.now()+5000 : 0;
  },
  async openGuideLink(id){
    if(typeof id!=='string'||!Object.hasOwn(guideLinks,id))throw new Error('Invalid guide');
    await shell.openExternal(guideLinks[id]);
  },
  async appearance(value){
    if(['system','light','dark'].includes(value))nativeTheme.themeSource=value;
  },
  async language(value){
    if(value!=='de' && value!=='en')return;
    const wasEnglish=en();
    language=value;
    if(en()!==wasEnglish)installMenu();
  },
  async init(locale) {
    await commands.language(locale);
    if(!ready){ready=true;if(initial){const target=initial;initial=null;await openSelection(target);}}
  },
  async create({type,relative}) {
    if(!ops.templates.includes(type))throw new Error('Invalid template');
    const base=relative==null?app.getPath('music'):await library.directory(relative);
    const dest=await newProjectDialog(path.join(base,T('Ohne Titel','Untitled')));
    if(!dest)return;
    const source=await ops.starter(dest,type);
    const doc=await project.createProject(dest,source);
    await openSelection(doc.directory);
  },
  async choose(type) {
    const target=await pick(type==='library'?type:'open');
    if(target)await openSelection(target);
  },
  async projectFolder(){
    const doc=await workspace.checkedProject();
    if(process.platform==='darwin'&&app.isPackaged)return library.enclosing(doc.directory);
    return library.select(path.dirname(doc.directory));
  },
  async browse(relative){return library.browse(relative);},
  async parentFolder(){return library.parent();},
  async select(relative){await openSelection(await library.target(relative));},
  async convert() {
    const sourceFile=await pick('import');
    if(!sourceFile)return;
    const result=await ops.prepareImport(sourceFile);
    const notes=shortReport(result);
    if(notes.length) {
      const {response}=await dialog.showMessageBox(win,{type:'info',message:T('Hinweise zur Umwandlung','Import notes'),
        detail:notes.join('\n').slice(0,2200),buttons:[T('Fortfahren','Continue'),T('Abbrechen','Cancel')],cancelId:1});
      if(response===1)return;
    }
    const p=path.parse(sourceFile);
    const target=await newProjectDialog(path.join(p.dir,p.name));
    if(!target)return;
    const doc=await project.createProject(target,result.source);
    await openSelection(doc.directory);
  },
  async rescan(force=true){await workspace.poll(force===true);},
  async printPreview({file,hash,part,written,paper,landscape}) {
    const doc=await workspace.currentScore();
    if(doc.path!==file||!hash||doc.hash!==hash)throw new Error(T('Die Partitur hat sich geändert.','The score changed.'));
    return ops.printPreview(doc,{signal:workspace.cancel.signal,part,written,paper,landscape});
  },
  async export({format,saveTake,part,hash,file,written,paper,landscape}) {
    const doc=await workspace.currentScore();
    if((part!==undefined||file!==undefined)&&(doc.path!==file||!hash||doc.hash!==hash))throw new Error(T('Die Partitur hat sich geändert.','The score changed.'));
    activeTask=new AbortController();
    try {
      const file=await ops.exportFile(doc,format,undefined,{signal:activeTask.signal,saveTake:saveTake===true,part,written,paper,landscape});
      return path.basename(file.path);
    } catch(e) {
      if(e.savedExport)throw new Error(T('Audio exportiert, aber die Aufnahme konnte nicht archiviert werden. ','Audio exported, but the recording could not be archived. ')+path.basename(e.savedExport)+' · '+e.message);
      if(e.code==='tool_missing'||e.code==='soundfont_missing'){
        const tool=e.code==='soundfont_missing'?T('Klangbibliothek','Sound library'):'FluidSynth';
        throw new Error(tool+T(' fehlt für diesen Audioexport. Du kannst weiterhin MIDI exportieren.',' is missing for this audio export. You can still export MIDI.'));
      }
      throw e;
    } finally {activeTask=null;}
  },
  async archive(opts) {
    const doc=await workspace.checkedProject();
    const choices={exports:opts?.exports===true,performances:opts?.performances===true,history:opts?.history===true};
    const result=await dialog.showSaveDialog(win,{defaultPath:doc.directory+'.zip',filters:[{name:'ZIP',extensions:['zip']}]});
    if(result.canceled)return;
    await workspace.historyQueue;
    if(doc.directory!==(await workspace.checkedProject()).directory)return;
    const output=await project.archiveProject(doc.directory,result.filePath,choices);
    shell.showItemInFolder(output);
    return path.basename(output);
  },
  async history(){return workspace.historyState();},
  async markingPreviews(){return require('./marking-preview.cjs').markingPreviews();},
  async scoreSettings({file,hash}){
    const doc=await workspace.currentScore();
    if(!doc.project||doc.path!==file||doc.hash!==hash)throw new Error(T('Die Partitur hat sich geändert.','The score changed.'));
    return require('./score-settings.cjs').readSettings(doc.source,{signal:workspace.cancel.signal});
  },
  async partView({file,hash,id,written}){return workspace.partView(file,hash,id,written);},
  async ensemble({file,hash}){
    const doc=await workspace.currentScore();
    if(!doc.project||doc.path!==file||doc.hash!==hash)throw new Error(T('Die Partitur hat sich geändert.','The score changed.'));
    return require('./ensemble.cjs').readEnsemble(doc.source,{signal:workspace.cancel.signal});
  },
  async editEvents({file,hash}){
    const doc=await workspace.currentScore();
    if(!doc.project||doc.path!==file||doc.hash!==hash)throw new Error(T('Die Partitur hat sich geändert.','The score changed.'));
    // One text crosses to the window much faster than thousands of objects.
    return JSON.stringify(await workspace.events(doc.source));
  },
  async previewEdit({file,hash,change}){
    const doc=await workspace.currentScore();
    if(!doc.project||doc.path!==file||doc.hash!==hash)throw new Error(T('Die Partitur hat sich geändert.','The score changed.'));
    return require('./session.cjs').previewEdit(doc.source,change,{signal:workspace.cancel.signal,pages:true});
  },
  async edit({file,hash,change}){
    const doc=await workspace.checkedProject();
    if(doc.path!==file||doc.hash!==hash)throw new Error(T('Die Partitur hat sich geändert.','The score changed.'));
    return workspace.edit(hash,change);
  },
  async restore({id,hash,file}){
    const doc=await workspace.checkedProject();
    if(doc.path!==file)throw new Error('The active project changed.');
    await workspace.restore(id,hash);
  },
  async files(){
    const doc=await workspace.checkedProject();
    return project.describeTakes(doc.directory,await project.listAssets(doc.directory));
  },
  async historyPreview(id){
    const source=await project.readSnapshot((await workspace.checkedProject()).directory,id);
    const data=await engine.engrave(source);
    return data.pages.map(p=>p.svg);
  },
  async recover(id) {
    const file=await project.restoreCopy((await workspace.checkedProject()).directory,id);
    shell.showItemInFolder(file);return path.basename(file);
  },
  async clear(){
    const doc=await workspace.checkedProject();
    const {response}=await dialog.showMessageBox(win,{type:'warning',buttons:[T('Abbrechen','Cancel'),T('Verlauf löschen','Delete history')],
      defaultId:0,cancelId:0,message:T('Gesicherte Versionen dieses Projekts endgültig löschen?','Permanently delete this project’s snapshots?'),
      detail:doc.directory+'\n'+T('Die Partitur und Exporte bleiben erhalten.','Your score and exports will be kept.')});
    if(response!==1 || doc.directory!==(await workspace.checkedProject()).directory)return;
    await workspace.historyQueue;
    return project.clearHistory(doc.directory);
  },
  async show(request) {
    if(request && typeof request==='object'){
      const doc=await guideProject(request.directory);
      return shell.showItemInFolder(doc.path);
    }
    const doc=workspace.document;
    if(!doc)throw new Error(T('Bitte einen Projektordner öffnen.','Open a project folder first.'));
    const file=request?await project.resolveAsset(doc.directory,request):doc.path;
    shell.showItemInFolder(file);
  },
  async listen(relative){return project.readAsset((await workspace.checkedProject()).directory,relative);},
  async copy(request){
    const text=typeof request==='string'?request:request?.text;
    if(typeof text !== 'string' || Buffer.byteLength(text)>4*1024*1024)throw new Error('Invalid text');
    if(typeof request!=='string')await guideProject(request.directory);
    clipboard.writeText(text);
  },
  async sample(){
    const source=await fs.readFile(path.join(__dirname,'templates/score.ly'),'utf8');
    const page=(await engine.engrave(source)).pages[0];
    const play=await engine.playback(source);
    return {svg:page.svg,midi:play.midi,barMap:play.bar_map};
  },
  async guide(){return fs.readFile(path.join(__dirname,'../docs/studio.md'),'utf8');},
  async repair(){return project.restoreDocs((await workspace.checkedProject()).directory);},
  async font(){
    try{if((await fs.stat(font)).size<128*1024**2)return await fs.readFile(font);}catch{}
    return null;
  }
};

function notifyError(e) {
  send('notice',{message:e.message||String(e)});
}
function openTarget(target) {
  if(!ready){initial=target;return;}
  openSelection(target).catch(notifyError);
}
function getPath(argv) {
  const prefix='--project-folder=';
  const folder=argv.find(s=>s.startsWith(prefix))?.slice(prefix.length);
  if(folder && path.isAbsolute(folder))return folder;
  const index=argv.indexOf('--project-folder');
  if(index>=0 && argv[index+1] && path.isAbsolute(argv[index+1]))return argv[index+1];
  return argv.find(s=>path.isAbsolute(s) && /\.ariolos$/i.test(s));
}
if(!app.requestSingleInstanceLock()){app.quit();}
else {
  initial=getPath(process.argv.slice(1));
  app.on('open-file',(event,file)=>{event.preventDefault();openTarget(file);});
  app.on('second-instance',(_event,argv)=>{
    desktop.present(win);
    const target=getPath(argv); if(target)openTarget(target);
  });
  // Electron skips window-all-closed on an explicit quit (also in tests), so
  // the closed event must not quit again.
  app.once('window-all-closed',()=>{
    let quitting=false;
    app.once('will-quit',()=>{quitting=true;});
    void workspace.historyQueue.finally(()=>{if(!quitting)app.quit();});
  });
  app.whenReady().then(start).catch(e=>{
    if(desktop.background)console.error(e);
    else dialog.showErrorBox('Ariolos Studio',e.message);
    app.quit();
  });
}

// The entry that install.ps1 adds to the Start menu cannot carry the ID of the app itself.
// Without it Windows shows a pinned Studio and its open window as two programs.
function nameShortcut() {
  const link=path.join(app.getPath('appData'),'Microsoft/Windows/Start Menu/Programs/Ariolos Studio.lnk');
  try{
    const {target,appUserModelId}=shell.readShortcutLink(link);
    if(target.toLowerCase()===process.execPath.toLowerCase() && appUserModelId!=='com.ariolos.studio')
      shell.writeShortcutLink(link,'update',{target,appUserModelId:'com.ariolos.studio'});
  }catch{/* Studio was not installed by the script. */}
}

async function start(){
  const ses=browser.defaultSession;
  ses.setPermissionRequestHandler(requestPermission);
  ses.setPermissionCheckHandler(()=>false);
  ses.on('will-download',event=>event.preventDefault());
  const csp="default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' blob:; media-src blob:; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";
  protocol.handle('studio',async request=>{
    if(!request.url.startsWith(base) || request.method!=='GET')return new Response(null,{status:403});
    const route=request.url.slice(base.length);
    let file;
    if(/^(?:index\.html|[a-z][a-z0-9-]*\.(?:js|css))$/.test(route)) file=path.join(__dirname,'renderer',route);
    if(/^(?:brand\/favicon-192\.png|fonts\/[a-z0-9-]+\.woff2)$/.test(route))file=path.join(resources,route);
    if(!file)return new Response(null,{status:404});
    const mime={'.js':'text/javascript','.css':'text/css','.html':'text/html; charset=utf-8','.png':'image/png','.woff2':'font/woff2'};
    try{return new Response(await fs.readFile(file),{headers:{'Content-Type':mime[path.extname(file)],
      'Content-Security-Policy':csp,'X-Content-Type-Options':'nosniff'}});}
    catch{return new Response(null,{status:404});}
  });

  ipcMain.handle('studio',async (event,name,...args)=>{
    if(!win || event.sender!==win.webContents || event.senderFrame!==win.webContents.mainFrame ||
       event.senderFrame.url!==url || typeof name!=='string' || !Object.hasOwn(commands,name) || args.length>1)
      return {ok:false,error:'Unavailable'};
    const exclusive=['restore','edit','export','archive','clear'];
    if((pending.has(name) && !['files','rescan','history','editEvents','partView'].includes(name)) || (exclusive.includes(name) && exclusive.some(k=>pending.has(k))))return {ok:false,error:T('Vorgang läuft bereits.','Already in progress.')};
    pending.add(name);
    try{return {ok:true,value:await commands[name](...args)};}
    catch(e){return {ok:false,error:['EACCES','EPERM'].includes(e.code)?T('Kein Zugriff. Öffne den Ordner über „Öffnen …“ oder wähle einen anderen Speicherort.','Access denied. Use Open… to select this folder or choose another location.'):e.code==='EEXIST'?T('Dieser Name ist bereits vergeben. Wähle einen neuen.','This name is taken. Please choose another.'):e.message};}
    finally{pending.delete(name);}
  });
  const icon=path.join(resources,'brand/favicon-192.png');
  if(released) {
    app.setAboutPanelOptions({credits:'Includes FFmpeg under the GNU LGPL 2.1 or later. See Help → Licenses.'});
    if(process.platform==='win32')nameShortcut();
  }
  if(app.dock&&!desktop.background)app.dock.setIcon(icon);
  win=new BrowserWindow({title:'Ariolos Studio',show:false,width:1290,height:875,minWidth:920,minHeight:625,icon,
    backgroundColor:'#f8f8f5',...(process.platform==='darwin'?{titleBarStyle:'hiddenInset',trafficLightPosition:{x:18,y:19}}:{}),
    webPreferences:{preload:path.join(__dirname,'preload.cjs'),sandbox:true,contextIsolation:true,nodeIntegration:false,
      backgroundThrottling:!desktop.background,
      webSecurity:true,webviewTag:false,spellcheck:false,navigateOnDragDrop:false}});
  installMenu();
  win.webContents.setWindowOpenHandler(()=>({action:'deny'}));
  win.webContents.on('will-navigate',e=>e.preventDefault());
  win.on('closed',()=>{win=null;workspace.close();activeTask?.abort();});
  desktop.onReady(win);
  await win.loadURL(url);
}

function installMenu(){
  if(desktop.background)return;
  const action=(id,key,label)=>({label,accelerator:'CmdOrCtrl+'+key,click:()=>send('action',{id})});
  Menu.setApplicationMenu(Menu.buildFromTemplate([
    ...(process.platform==='darwin'?[{role:'appMenu'}]:[]),
    {label:T('Datei','File'),submenu:[action('new','N',T('Neues Projekt','New project')),action('open','O',T('Öffnen …','Open…')),
      ...(process.platform==='darwin'?[]:[action('library','Shift+O',T('Projektliste öffnen …','Browse projects…'))]),
      action('import','I','Import'),{type:'separator'},
      action('export','E','Export'),action('archive','Shift+S',T('Projekt verpacken','Package project')),{type:'separator'},{role:'close'}]},
    {role:'editMenu'},{label:T('Ansicht','View'),submenu:[action('reload','R',T('Neu einlesen','Check again')),
      action('sidebar','\\',T('Projektliste','Projects')),action('fit','0',T('Seitenbreite','Fit width')),
      action('plus','=',T('Vergrößern','Zoom in')),action('minus','-',T('Verkleinern','Zoom out')),
      action('compose','J',T('Mit KI komponieren','Compose with AI')),{role:'togglefullscreen'}]},
    {role:'windowMenu'},{label:T('Hilfe','Help'),submenu:[action('guide','/',T('Handbuch','Manual')),
      ...(released ? [{
        label:T('Lizenzen und Quelltexte …','Licenses and sources…'),
        click:()=>shell.showItemInFolder(path.join(process.resourcesPath,'Licenses','THIRD-PARTY.txt'))
      }]:[])]}
  ]));
}
