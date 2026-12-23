import {writtenInterval,writtenLabel} from './written.js'
import {Player} from './player.js'
import * as score from './score.js'
import {unpackPages} from './page-transfer.js'
import {chosenPaper,printPreview} from './print-preview.js'
import * as editor from './editor.js'
import {compose} from './compose.js'
import {$,el,t,english,button,action,modal,dismiss,report,toast,busy,imageURL,localize,changeIcon,clock,basename} from './ui.js'

import * as panels from './panels.js'
import {navigate} from './navigate.js'
import {showParts,updatePartSwitcher} from './part-switcher.js'

const api=window.studio
let doc, summary, notices=[], state='', valid=false, audioReady=false
let fullScore,partId='',written='',canWrite=false,viewRevision=0,exportScope
const tunings=new Map()
let sampleUrl, assetUrl, audio, generation=0, historyRequest=0, browseRequest=0
let versions={history:[]}, library
let shownLoop=null
const player=new Player(({time,duration,playing,loop})=>{
  changeIcon(button(doc?'play':'demo'),playing?'pause':'play')
  $('position').textContent=clock(time)
  $('duration').textContent=clock(duration)
  $('seek').max=duration || 1
  $('seek').value=time
  $('seek').style.setProperty('--played',(duration?time/duration*100:0)+'%')
  if(doc&&loop!==shownLoop){
    shownLoop=loop
    score.showLoop(loop)
    loopLabel()
  }
  if(doc)score.follow(time,playing)
})
function loopLabel(){
  const control=button('loop'),loop=player.loop
  const bars=loop&&(loop.first===loop.last?t('Takt ','Bar ')+loop.first:
    t('Takte ','Bars ')+loop.first+'–'+loop.last)
  control.setAttribute('aria-pressed',String(!!loop))
  control.title=(loop?t('Schleife ausschalten','Turn off loop')+' · '+bars:
    t('Ausgewählte Takte oder ganzes Stück in Schleife','Loop selected bars or entire score'))+
    t(' · ⇧ Leertaste',' · Shift+Space')
  control.setAttribute('aria-label',control.title)
}
function toggleLoop(){
  if(!audioReady||$('editStrip').getAttribute('aria-busy')==='true')return
  if(player.loop)player.clearLoop()
  else {
    const bars=score.loopBars(editor.playbackRange())
    if(!bars?.every(Number.isInteger)||!player.setLoop(...bars)){
      toast(t('Diese Takte bilden bei der Wiedergabe keinen zusammenhängenden Abschnitt.',
        'These bars do not play as a continuous passage.'))
      return
    }
  }
  $('pages').focus({preventScroll:true})
}
function volume(value){
  const level=Math.max(0,Math.min(1,Number(value)))
  $('volume').value=level
  $('volume').style.setProperty('--played',level*100+'%')
  player.setVolume(level)
  changeIcon(button('mute'),level>0?'volume':'mute')
  if(level>0)localStorage.volume=level
}
function practiceTempo(percent){
  player.setSpeed(percent/100)
  const control=$('practiceTempo'),slider=$('playbackSpeed')
  const level=Math.round(player.speed*100)
  const label=level+' %'
  control.textContent=(english?String(player.speed):String(player.speed).replace('.',','))+'×'
  control.title=t('Übetempo','Practice speed')+' · '+label
  control.setAttribute('aria-label',control.title)
  control.classList.toggle('adjusted',level!==100)
  slider.value=level
  slider.setAttribute('aria-valuetext',label)
  slider.style.setProperty('--played',(level-25)/175*100+'%')
  $('speedValue').value=label
  for(const preset of $('tempoPanel').querySelectorAll('[data-speed]'))
    preset.setAttribute('aria-pressed',String(+preset.dataset.speed===level))
}
function closeTempo(){
  $('tempoPanel').hidePopover()
  $('pages').focus({preventScroll:true})
}
function stopRecording(){
  if(audio){audio.pause();audio.removeAttribute('src');audio.load();audio.remove();audio=null}
  if(assetUrl){URL.revokeObjectURL(assetUrl);assetUrl=null}
}
function setStatus(status){
  state=status
  const label={
    pending:t('Prüfe Partitur …','Checking score…'), ready:t('Aktuell','Up to date'),
    error:t('Dateifehler','File error'),missing:t('Datei fehlt','File unavailable')
  }
  $('statusText').textContent=label[status]||''
  $('status').dataset.state=status
  $('status').title=t('Erneut einlesen','Check again')
  document.querySelectorAll('button[data-cmd=export]').forEach(btn=>btn.disabled=!valid)
  button('navigate').disabled=!valid||!summary?.barLabels?.length
  button('play').disabled=!audioReady
  button('loop').disabled=!audioReady
  $('practiceTempo').disabled=!audioReady
  if(!audioReady)$('tempoPanel').hidePopover()
  loopLabel()
  arrows()
  $('seek').disabled=!audioReady
  button('stop').disabled=!audioReady
  updatePartSwitcher({parts:fullScore?.summary.parts||[],active:partId,enabled:valid,choose:switchPart,written,canWrite})
  $('meta').textContent=summary ? summary.bars+(summary.bars===1?t(' Takt',' bar'):t(' Takte',' bars'))+'   ·   '+summary.parts.length+(summary.parts.length===1?t(' Stimme',' part'):t(' Stimmen',' parts')):''
  $('notices').hidden=!notices.length
  $('notices').textContent=notices.length+(notices.length===1?t(' Hinweis',' notice'):t(' Hinweise',' notices'))
}
function workspace(data){
  player.stop();stopRecording();dismiss()
  practiceTempo(100)
  if(player.loop)player.clearLoop()
  editor.reset()
  $('toast').hidden=true
  generation++
  if(sampleUrl){URL.revokeObjectURL(sampleUrl);sampleUrl=null}
  doc=data
  versions={history:[]}
  summary=fullScore=exportScope=null;partId=written='';canWrite=false;tunings.clear();viewRevision++
  notices=[];valid=audioReady=false
  score.clearPages()
  score.resize(0)
  $('warning').hidden=true
  $('welcome').hidden=true
  $('workspace').hidden=$('crumb').hidden=$('outputs').hidden=$('scoreView').hidden=$('sidebarTools').hidden=false
  $('chooseScore').hidden=true
  document.querySelectorAll('[data-proj]').forEach(x=>x.hidden=!doc.project)
  const name=basename(doc.project?doc.directory:doc.path)
  $('projectName').textContent=name
  $('parentPath').textContent=doc.displayPath.slice(0,-name.length)
  pathLabel()
  document.title=name+' — Ariolos Studio'
  $('duration').textContent=$('position').textContent='0:00'
  $('seek').value=0
  setStatus('pending')
  library=null
  panels.listLibrary(library,doc)
  if(doc.project)browse(api.projectFolder(),true)
  refreshHistory()
}

function update(type,data){
  if(type==='action'){if(!$('modal').open)run(data.id);return}
  if(type==='open'){workspace(data);return}
  if(type==='notice'){toast(data.message);return}
  if(type==='library'){++browseRequest;browsing=false;showLibrary(data);return}
  if(type==='files'){refreshHistory();return}
  if(type==='pending') {
    viewRevision++
    valid=false
    editor.invalidate()
    doc.hash=data.hash
    panels.takeLabels(doc)
    $('warning').hidden=true
    setStatus('pending')
    return
  }
  if(type==='error') {
    viewRevision++
    valid=false
    editor.invalidate({failed:true})
    if(data.missing){doc.hash=null;panels.takeLabels(doc)}
    $('warning').hidden=false
    const hint=summary?t('Vorschau und Ton zeigen den letzten gültigen Stand. ','Preview and audio use the last valid score. '):''
    $('warning').querySelector('span').textContent=hint+data.message
    setStatus(data.missing?'missing':'error')
    return
  }
  if(type==='ready'){
    data.pages=unpackPages(fullScore?.pages,data.pages)
    fullScore=data
    const target=data.summary.parts.find(p=>p.streams?.[0]===partId)
    // An ensemble edit can remove the open part or ask to focus a
    // different instrument. In that case, display the full saved score.
    if(!target||(data.summary.parts.length<2&&!written)||(data.editFocus&&!target.streams.includes(data.editFocus.stream)))partId=''
    for(const id of tunings.keys())if(!data.summary.parts.some(p=>p.streams?.[0]===id))tunings.delete(id)
    if(partId)projectView(data,partId,false,written).catch(report)
    else paintScore(data)
  }
}

function paintScore(data){
  ++generation
  player.stop()
  if(player.loop)player.clearLoop()
  valid=true
  $('warning').hidden=true
  summary=data.summary
  written=data.written||''
  canWrite=!!data.canWrite
  const tuning=writtenInterval(written)
  const sound=(key,drum)=>drum?key:key-(tuning?.semitones||0)
  notices=[...data.warnings]
  score.paint(data,n=>{if(audioReady)player.seekBar(n)},()=>{if(audioReady&&!player.playing&&!player.starting)run('play')})
  editor.ready(doc.path,data,(bar,keys,drum)=>{
    if(audioReady&&!player.playing&&!player.starting)player.seekBar(bar)
    const sounding=keys.map(k=>sound(k,drum)).filter(k=>k>=0&&k<=127)
    if(sounding.length)player.audition(sounding,undefined,drum).catch(()=>{})
  },(key,velocity,drum)=>{
    const note=sound(key,drum)
    if(note>=0&&note<=127)player.audition([note],velocity,drum).catch(()=>{})
  },(keys,program)=>{
    if(player.playing||player.starting)player.pause()
    player.audition(keys,64,false,program).catch(()=>{})
  })
  audioReady=false
  if(data.midi){
    const epoch=generation
    player.load(data.midi,data.barMap).then(()=>{
      if(epoch===generation){audioReady=player.duration>0;setStatus(state)}
    }).catch(e=>{if(epoch===generation){notices.push(e.message);setStatus(state)}})
  } else notices.push(data.audioError || t('Wiedergabe nicht verfügbar.','Playback unavailable.'))
  $('scoreView').dataset.partId=partId
  setStatus('ready')
}

async function projectView(scoreData,id,switched=false,tuning=''){
  const token=++viewRevision
  const {hash}=scoreData
  const file=doc.path
  let view
  try{
    if(id)view=await api.partView({file,hash,id,written:tuning})
  }catch(e){
    if(viewRevision!==token)return
    if(tuning&&!switched){
      toast(t('Zurück zur klingenden Stimme. ','Back to concert pitch. ')+editor.errorText(e))
      return projectView(scoreData,id)
    }
    if(switched){
      toast(t('Diese Stimme konnte nicht geöffnet werden. ','Could not open this part. ')+editor.errorText(e))
      return
    }
    toast(t('Zurück zur Gesamtpartitur. ','Back to the full score. ')+editor.errorText(e))
    id=''
  }
  if(viewRevision!==token||doc?.path!==file||doc.hash!==hash||scoreData!==fullScore)return
  const data=view?{...scoreData,...view,full:scoreData}:{...scoreData}
  if(switched){
    if(!valid||$('editStrip').getAttribute('aria-busy')==='true')return
    if(id)tunings.set(id,tuning)
    const origin=editor.editPoint()
    const position=origin??score.readingPosition()
    const bar=position.bar
    const included=data.summary.streams?.includes(origin?.stream)
    data.editFocus=included?origin:bar?{
      stream:id||data.summary.streams?.[0],bar,index:0,head:0,beat:origin?.beat,voice:origin?.voice,
    }:null
    data.switched=true
    editor.invalidate()
    $('part').value=''
    partId=id
    paintScore(data)
    if(!editor.editing())score.restoreReadingPosition(position)
    $('pages').focus({preventScroll:true})
    return
  }
  if(id)tunings.set(id,tuning)
  partId=id
  paintScore(data)
}

async function switchPart(id,tuning=tunings.get(id)||''){
  if(!valid||!fullScore||(id===partId&&tuning===written)||$('editStrip').getAttribute('aria-busy')==='true')return
  const current=fullScore
  if(id&&!current.summary.parts.some(p=>p.streams?.[0]===id))return
  try{
    await busy(t('Setze Noten …','Engraving…'),()=>projectView(current,id,true,tuning))
  }catch(e){report(e)}
}

function pathLabel(){
  const path=doc.project?doc.directory:doc.path
  $('path').title=path+'\n'+t('Pfad kopieren','Copy path')
  $('path').setAttribute('aria-label',$('path').title)
}
function showLibrary(data){
  library=data
  $('sidebar').hidden=$('workspace').hidden=false
  $('welcome').hidden=true
  if(!doc){
    player.stop()
    $('chooseScore').hidden=false
  }
  panels.listLibrary(library,doc)
}
let browsing=false
async function browse(request,quiet=false){
  const n=++browseRequest
  browsing=true
  try{
    const list=await request
    if(n===browseRequest){
      if(!quiet)showLibrary(list)
      else {library=list;panels.listLibrary(library,doc)}
    }
  }catch(e){if(n===browseRequest&&!quiet)report(e)}
  finally{if(n===browseRequest)browsing=false}
}
function arrows(){
  const ok=doc?.project && valid && doc.hash===versions.hash
  button('undo').disabled=!ok || !versions.previous
  button('redo').disabled=!ok || !versions.next
  for(const [cmd,id] of [['undo',versions.previous],['redo',versions.next]]){
    const btn=button(cmd)
    const entry=ok&&versions.history.find(x=>x.id===id)
    const label=t(...btn.dataset.tip.split('|'))
    btn.title=entry?label+' · score.ly · '+new Date(entry.time).toLocaleString(document.documentElement.lang):label
    btn.setAttribute('aria-label',btn.title)
  }
}
async function refreshHistory(open=false){
  if(!doc?.project)return
  const now=doc,n=++historyRequest
  try{
    const result=await api.history()
    if(now!==doc)return
    if(n===historyRequest){
      versions=result
      arrows()
    }
    if(open)panels.historyList(result)
  }catch(e){if(now===doc && open)report(e)}
}
async function restore(id,hash){
  if(!id||!hash||!valid||hash!==doc.hash){
    toast(t('Die Partitur hat sich geändert. Öffne den Verlauf erneut.','The score changed. Open history again.'))
    return
  }
  dismiss()
  try{
    await busy(t('Stelle Stand wieder her …','Restoring version…'),()=>api.restore({id,hash,file:doc.path}))
  }finally{await refreshHistory()}
}
async function openAssets(){
  const target=doc
  const files=await busy(t('Lade Exporte …','Loading exports…'),()=>api.files())
  if(doc===target && files){
    panels.assets(files,doc,stopRecording)
    document.querySelector('#modal [data-cmd=export]').disabled=!valid
  }
}
function archive(){
  const nodes=[el('p','',t('Das ZIP enthält die Partitur, die Startdatei und die beiden Anleitungen. Weitere Inhalte sind optional.','The ZIP includes your score, launcher and two guides. Choose any extras.'))]
  for(const [name,title] of [['exports',t('Exporte','Exports')],['performances',t('Aufnahmen','Recordings')],['history',t('Verlauf','History')]]){
    const row=el('label','check')
    const box=el('input')
    box.type='checkbox';box.name=name
    row.append(box,title);nodes.push(row)
  }
  nodes.push(el('small','',t('Nur unterstützte Dateitypen. Eigene Skripte und Skizzen bleiben im Ordner.','Supported files only. Custom scripts and sketches stay in the folder.')),
    action(t('ZIP erstellen','Create ZIP'),'zip','package','primary'))
  modal(t('Projekt verpacken','Package project'),nodes)
}
async function guide(){
  const handout=await api.guide()
  const notes=el('div','manual')
  let code=null,table=null
  for(const text of handout.split('\n')){
    const line=code?text:text.replace(/(?<!!)\[([^\]]+)\]\([^)]+\)/g,'$1').replaceAll('**','')
    if(line.startsWith('```')){if(!code){code=el('pre');notes.append(code)}else code=null;continue}
    if(code){code.textContent+=line+'\n';continue}
    if(line.startsWith('# ') || line.startsWith('!['))continue
    if(line.startsWith('|')) {
      if(line.startsWith('| ---'))continue
      const cell=table?'td':'th'
      if(!table){table=el('table');notes.append(table)}
      const row=el('tr')
      for(const field of line.slice(1,-1).split('|'))row.append(el(cell,'',field.trim().replaceAll('`','')))
      table.append(row)
      continue
    }
    table=null
    if(line.startsWith('## '))notes.append(el('h3','',line.slice(3)))
    else if(line.startsWith('### '))notes.append(el('h4','',line.slice(4).replaceAll('`','')))
    else if(line){
      if(line.startsWith('- '))notes.append(el('li','',line.slice(2).replaceAll('`','')))
      else if(line.startsWith('  ') && notes.lastElementChild?.matches('li'))notes.lastElementChild.append(' '+line.trim().replaceAll('`',''))
      else notes.append(el('div','',line.replaceAll('`','')))
    }
  }
  const intro=el('p','info',t('Klicke auf eine Note, Pause oder ein Zeichen, um es zu bearbeiten. N startet die Eingabe, Esc beendet sie. Über ‹/› bearbeitest du score.ly direkt. Außerhalb des Editors startet ein Doppelklick die Wiedergabe ab einem Takt. Mit Umschalt-Klick erweiterst du die Taktauswahl.','Click a note, rest or marking to edit it. N starts input and Esc ends it. Open ‹/› to edit score.ly directly. Outside the editor, double-click a measure to play from there. Shift-click to extend the selection.'))
  const buttons=doc?.project?[action(t('Fehlende Anleitungen wiederherstellen','Restore missing guides'),'repair','refresh','outline')]:[]
  modal(t('Ariolos-Handbuch','Ariolos manual'),[intro,...buttons,notes],'wide')
}
async function copy(text) {
  await api.copy(text)
  toast(t('In die Zwischenablage kopiert','Copied to clipboard'))
}
async function togglePlayback(){
  if(!audioReady)return
  if(player.playing||player.starting){player.pause();return}
  stopRecording()
  player.setHarmonies(editor.playbackChords())
  await player.play()
  $('duration').title=player.bank?.size?'MuseScore General HQ':t('Integrierter Synthesizer','Built-in synthesizer')
}
async function run(id,node) {
  if(!$('busy').hidden)return
  if(!doc && !['lang','guide','compose','dismiss','new','open','library','select','browse','up','reloadLibrary','import','demo','template','example'].includes(id))return
  const data=node?.closest('[data-id],[data-file],[data-format],[data-relative],[data-template]')?.dataset || {}
  try{
    switch(id){
      case 'lang':localize(true);editor.labels();practiceTempo(player.speed*100);await api.language(document.documentElement.lang);score.updateLabels();if(doc){setStatus(state);pathLabel()}panels.listLibrary(library,doc);break
      case 'dismiss':dismiss();break
      case 'guide':await guide();break
      case 'navigate':{
        if(button('navigate').disabled||$('editStrip').getAttribute('aria-busy')==='true')return
        const current=summary,dest=score.destinations()
        navigate({...dest,recent:editor.recentEdits(),bar:editor.currentBar()??dest.bar,jump:bar=>{
          if(!valid||current!==summary)return
          const editing=editor.editing()
          if(editing&&!editor.jump(bar)){
            toast(t('Dieser Takt lässt sich nur im Quelltext bearbeiten.','Edit this measure in the source.'))
            return
          }
          const n=score.jump(bar,editing)
          if(n!=null&&audioReady&&(!editing||player.playing))player.seekBar(n)
        }})
        break
      }
      case 'compose':compose(doc?.project?doc.directory:null);break
      case 'sidebar':$('sidebar').hidden=!$('sidebar').hidden;break
      case 'new':panels.newProject();break
      case 'template':case 'example':{
        dismiss()
        const type=id==='example'?'example':data.template
        await busy(t('Erstelle Projekt …','Creating project…'),()=>api.create({type,relative:library?.relative}))
        break
      }
      case 'open':case 'library':dismiss();await api.choose(id);break
      case 'browse':await browse(api.browse(data.relative));break
      case 'select':await api.select(data.relative);break
      case 'up':
        if(library?.canGoUp)await browse(library.relative
          ?api.browse(library.relative.split('/').slice(0,-1).join('/'))
          :api.parentFolder())
        break
      case 'reloadLibrary':if(library)await browse(api.browse(library.relative));break
      case 'import':dismiss();await busy(t('Importiere …','Importing…'),()=>api.convert());break
      case 'demo':case 'play':await togglePlayback();break
      case 'loop':toggleLoop();break
      case 'stop':player.stop();stopRecording();break
      case 'mute':volume(Number($('volume').value)?0:(localStorage.volume||.8));break
      case 'fit':case 'plus':case 'minus':score.resize(id==='fit'?0:id==='plus'?.1:-.1);break
      case 'history':await refreshHistory(true);break
      case 'undo':await restore(versions.previous,versions.hash);break
      case 'redo':await restore(versions.next,versions.hash);break
      case 'restore':await restore(data.id,node.dataset.hash);break
      case 'assets':if(doc.project)await openAssets();break
      case 'deselect':score.select(null);break
      case 'show':await api.show();break
      case 'path':await copy(doc.project?doc.directory:doc.path);break
      case 'brief':{
        const scope=node?.closest('#selection')?score.context():''
        const guide=doc.project
          ?t('Lies ARIOLOS.md im Projektordner.','Read ARIOLOS.md in the project folder.')
          :t('Die Notationsregeln findest du unter „ariolos docs“.','Run “ariolos docs” for notation rules.')
        const edit=t('Bearbeite die Datei direkt in Strict LilyPond.','Edit this file directly in Strict LilyPond.')
        const check=doc.project
          ?t('Prüfe im Projektordner mit „ariolos check score.ly --json“.','Run “ariolos check score.ly --json” in the project folder.')
          :t('Prüfe die Datei mit „ariolos check“ und ihrem Pfad.','Run “ariolos check” with the file path.')
        await copy([doc.path,scope,[guide,edit,check].join(' ')].filter(Boolean).join('\n'))
        break
      }
      case 'reload':await api.rescan();await refreshHistory();break
      case 'warnings':modal(t('Hinweise','Notices'),[el('pre','',notices.join('\n\n'))],'wide');break
      case 'repair':{
        const names=await api.repair()
        dismiss();toast(names.length?names.join(' · '):t('Alle Anleitungen sind vorhanden.','Both guides already exist.'));break
      }
      case 'archive':if(doc.project)archive();break
      case 'zip':{
        const opts=Object.fromEntries([...$('dialogBody').querySelectorAll('input')].map(b=>[b.name,b.checked]))
        dismiss()
        const result=await busy(t('Verpacke …','Packaging…'),()=>api.archive(opts))
        if(result)toast(result);break
      }
      case 'export':
        if(valid){
          exportScope={file:doc.path,hash:doc.hash,part:partId||undefined,written}
          panels.exportMenu(doc.project,partId&&(summary.parts[0]?.name||partId),writtenLabel(written,!english))
        }
        else toast(t('Eine gültige Partitur ist erforderlich.','A valid score is required.'))
        break
      case 'printPreview':{
        const {file,hash,part,written}=exportScope
        await printPreview(paper=>api.printPreview({file,hash,part,written:written||undefined,...paper}))
        break
      }
      case 'format':{
        const format=data.format
        const drawn=['pdf','svg'].includes(format)
        const saveTake=['mp3','wav'].includes(format)&&!!$('saveTake')?.checked
        dismiss()
        if(!valid||!exportScope||exportScope.file!==doc.path||exportScope.hash!==doc.hash||exportScope.written!==written||exportScope.part!==(partId||undefined))
          throw new Error(t('Die Partitur hat sich geändert. Öffne den Export erneut.','The score changed. Open Export again.'))
        const output=await busy(t('Exportiere …','Exporting…'),()=>api.export({format,saveTake,...exportScope,
          ...(drawn&&chosenPaper()),written:written&&drawn?written:undefined}))
        if(output)toast(saveTake?output+t(' exportiert und archiviert',' exported and archived'):t('Gespeichert · ','Saved · ')+output)
        break
      }
      case 'preview':{
        const target=doc, snapshot=versions
        const pages=await busy(t('Lade Version …','Loading version…'),()=>api.historyPreview(data.id))
        if(target===doc&&pages)panels.preview(data.id,snapshot,pages)
        break
      }
      case 'recover':{
        const file=await api.recover(data.id)
        dismiss();toast(file);break
      }
      case 'clear':await api.clear();await refreshHistory(true);break
      case 'reveal':await api.show(data.file);break
      case 'listen':{
        const now=doc,target=$('clipPlayer')
        const bytes=await api.listen(data.file)
        if(doc!==now || !target?.isConnected)return
        player.pause();stopRecording()
        assetUrl=URL.createObjectURL(new Blob([bytes],{type:/\.mp3$/i.test(data.file)?'audio/mpeg':'audio/wav'}))
        audio=el('audio')
        audio.controls=true;audio.src=assetUrl;audio.title=data.file
        audio.onplay=()=>player.pause()
        target.replaceChildren(audio)
        $('modal').scrollTop=0
        await audio.play()
        break
      }
    }
  }catch(e){report(e)}
}
localize()
editor.labels()
volume(localStorage.volume||.8)
document.addEventListener('click',e=>{
  const node=e.target.closest('button[data-cmd]')
  if(node && !node.disabled)run(node.dataset.cmd,node)
})
document.addEventListener('keydown',e=>{
  if($('markOptions').matches(':popover-open')){
    if(e.key==='Escape'){
      e.preventDefault()
      $('markOptions').hidePopover()
      $('pages').focus({preventScroll:true})
    }
    return
  }
  if(e.target===$('markRank')&&['Enter',' '].includes(e.key))return
  if($('tempoPanel').matches(':popover-open')){
    if(e.key==='Escape'||(e.key==='Enter'&&e.target===$('playbackSpeed'))){
      e.preventDefault()
      closeTempo()
    }else if(e.code==='Space'&&e.target===$('playbackSpeed')){
      e.preventDefault()
      if(!e.repeat)run('play')
    }
    return
  }
  if(e.target===$('practiceTempo')&&['Enter',' '].includes(e.key))return
  if($('modal').open||!$('busy').hidden||e.target.matches('input,select,textarea,audio'))return
  if((e.metaKey||e.ctrlKey)&&!e.altKey&&!e.shiftKey&&e.key.toLowerCase()==='j'){
    e.preventDefault()
    if(!e.repeat)run('compose')
    return
  }
  // Some keyboard layouts have a dedicated + key instead of Shift and =.
  if(doc&&valid&&(e.metaKey||e.ctrlKey)&&!e.altKey&&['+','=','-','0'].includes(e.key)){
    e.preventDefault()
    run(e.key==='0'?'fit':e.key==='-'?'minus':'plus')
    return
  }
  if(doc&&valid&&(e.metaKey||e.ctrlKey)&&e.shiftKey&&!e.altKey&&e.key.toLowerCase()==='p'&&!$('partView').hidden){
    e.preventDefault()
    if(!e.repeat&&$('editStrip').getAttribute('aria-busy')!=='true')showParts()
    return
  }
  if(doc&&(e.metaKey||e.ctrlKey)&&!e.altKey&&!e.shiftKey&&e.key.toLowerCase()==='g'){
    e.preventDefault()
    if(!e.repeat)run('navigate')
    return
  }
  if(doc?.project&&editor.editing()&&(e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==='z'){
    const cmd=e.shiftKey?'redo':'undo'
    e.preventDefault()
    if(!button(cmd).disabled)run(cmd)
    return
  }
  if(doc?.project&&editor.handleKey(e)){e.preventDefault();return}
  if(doc&&e.code==='Space'&&e.shiftKey&&!e.ctrlKey&&!e.metaKey&&!e.altKey){
    e.preventDefault()
    if(!e.repeat)run('loop')
    return
  }
  if(e.key==='Escape'){score.select(null);return}
  if(e.target.matches('button:focus-visible'))return
  if(e.code==='Space' && (doc || !library)){e.preventDefault();if(!e.repeat)run(doc?'play':'demo')}
})
$('seek').oninput=e=>player.seek(+e.target.value)
$('volume').oninput=e=>volume(e.target.value)
$('playbackSpeed').oninput=e=>practiceTempo(+e.target.value)
$('tempoPanel').onclick=e=>{
  const preset=e.target.closest('[data-speed]')
  if(preset){
    practiceTempo(+preset.dataset.speed)
    closeTempo()
  }
}
$('tempoPanel').onfocusout=e=>{
  if(e.relatedTarget&&!$('tempoPanel').contains(e.relatedTarget)&&e.relatedTarget!==$('practiceTempo'))
    $('tempoPanel').hidePopover()
}
api.subscribe((type,data)=>{try{update(type,data)}catch(e){report(e)}})
window.addEventListener('focus',()=>{if(doc)api.rescan(false).catch(()=>{});if(library&&!browsing)browse(api.browse(library.relative),true)})
window.addEventListener('pagehide',()=>{player.dispose();stopRecording()})

async function boot(){
  try {await api.init(document.documentElement.lang)} catch(e){report(e)}
  if(doc||library)return
  try{
    const data=await api.sample()
    if(doc||library)return
    const img=el('img')
    sampleUrl=imageURL(data.svg)
    img.alt='Piano';img.src=sampleUrl
    $('demoPage').append(img)
    await player.load(data.midi,data.barMap)
    if(!doc){audioReady=true;button('demo').disabled=false}
  }catch(e){$('demoPage').textContent=e.message}
}
boot()
