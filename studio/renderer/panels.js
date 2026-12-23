import {$,el,t,action,modal,imageURL,icon} from './ui.js'
import {paperChoice} from './print-preview.js'

export function newProject(){
  const templates=[
    ['empty','file',t('Leer','Empty'),t('Ein neutrales Notensystem','One unnamed staff')],
    ['piano','keyboard',t('Klavier','Piano'),t('Zwei Notensysteme','Grand staff')],
    ['violin-piano','duo',t('Violine und Klavier','Violin and piano'),t('Violine im Violinschlüssel','Violin in treble clef')],
    ['cello-piano','duo',t('Cello und Klavier','Cello and piano'),t('Cello im Bassschlüssel','Cello in bass clef')],
    ['quartet','quartet',t('Streichquartett','String quartet'),t('Zwei Violinen, Viola und Cello','Two violins, viola and cello')],
    ['jazz','jazz',t('Jazzquintett','Jazz quintet'),t('Trompete, Tenorsax, Klavier, Bass, Drums','Trumpet, tenor sax, piano, bass and drums')],
    ['orchestra','ensemble',t('Sinfonieorchester','Symphony orchestra'),t('30 Stimmen mit Schlagwerk','30 parts including percussion')],
  ]
  const grid=el('div','templateGrid')
  for(const [key,symbol,title,subtitle] of templates){
    const box=action('','template',symbol,'template')
    box.dataset.template=key
    const text=el('span')
    text.append(el('strong','',title),el('small','',subtitle))
    box.append(text)
    grid.append(box)
  }
  modal(t('Neues Projekt','New project'),[
    el('p','',t('Wähle die Besetzung. Jede Vorlage beginnt mit einem leeren Takt.','Choose the instruments. Each template starts with one empty measure.')),
    grid,action(t('Mit der Klavierminiatur beginnen · 4 Takte','Start with the piano example · 4 bars'),'example','score','demoLink')
  ],'wide templates')
}

export function exportMenu(project,part,written){
  const nodes=[el('p','',project?t('Deine Dateien landen im Projektordner unter exports/.','Files are saved in the exports/ folder of your project.'):t('Wähle ein Format und dann einen Speicherort.','Choose a format, then a location.'))]
  if(written)nodes.splice(0,1,el('p','',t('PDF und SVG zeigen die geschriebene Stimme in '+written+'. Alle anderen Formate verwenden klingende Tonhöhen.',
    'PDF and SVG show written pitch ('+written+'). All other formats use concert pitch.')))
  if(part)nodes.unshift(el('strong','',t('Einzelstimme · ','Part · ')+part))
  function group(title,options){
    const formats=el('div','formats')
    for(const [key,label,desc] of options){
      const item=action('','format',null,'outline')
      item.dataset.format=key
      item.append(el('strong','',label),el('small','',desc))
      formats.append(item)
    }
    nodes.push(el('span','label',title),formats)
  }
  group(part?t('Einzelstimme','Part'):t('Partitur','Score'),[['pdf','PDF',t('Drucken','Print')],['svg','SVG',t('Grafik','Graphic')]])
  const paper=paperChoice()
  paper.append(action(t('Druckvorschau','Print preview'),'printPreview','score','outline'))
  nodes.push(paper)
  group(t('Weiterbearbeiten','Edit elsewhere'),[
    ['musicxml','MusicXML',t('Notation','Notation')],['mscz','MuseScore','.mscz'],['midi','MIDI',t('Noten und Timing','Notes and timing')]
  ])
  group('Audio',[['mp3','MP3',t('Kleine Datei','Small file')],['wav','WAV',t('Unkomprimiert','Uncompressed')]])
  if(project&&!part){
    const option=el('label','check archiveOption')
    const box=el('input');box.type='checkbox';box.id='saveTake'
    const text=el('span')
    text.append(el('strong','',t('Aufnahme zusätzlich archivieren','Also archive this recording')),
      el('small','',t('Nur für MP3 und WAV. Sichert eine Kopie des Tons zusammen mit den damaligen Noten und der MIDI-Datei.','MP3 and WAV only. Keep a copy of the audio with the matching score and MIDI file.')))
    option.append(box,text)
    nodes.push(option,action(t('Exporte und Aufnahmen ansehen','View exports and recordings'),'assets','files','link'))
  }
  modal(t('Exportieren','Export'),nodes,'exportDialog')
}

export function listLibrary(library,doc){
  const target=$('libraryItems')
  target.replaceChildren()
  $('libraryPath').hidden=$('reloadLibrary').hidden=!library
  function item(name,cmd,type,relative,active){
    const node=action('',cmd,type==='project'?null:type,active?'active':'')
    const label=el('span','',name)
    if(type==='project'){
      const image=el('img')
      image.src='brand/favicon-192.png';image.alt='Ariolos'
      node.append(image)
    }
    node.append(label)
    node.title=name
    if(relative!=null)node.dataset.relative=relative
    if(type==='folder')node.append(icon('arrow'))
    if(active)node.setAttribute('aria-current','page')
    target.append(node)
  }
  const current=doc&&(doc.project?doc.directory:doc.path)
  if(!library){
    if(doc)item(current.split(/[\\/]/).at(-1),'show',doc.project?'project':'file',null,true)
    if(window.studio.mac)target.append(el('p','sideText',t(
      'Mit „Öffnen …“ kannst du auch einen Ordner mit Projekten auswählen.',
      'You can also use Open… to choose a folder of projects.')))
    return
  }
  const {rootName,relative,directoryPath,canGoUp,entries,truncated}=library
  $('directory').textContent=relative.split('/').at(-1)||rootName
  $('directory').title=directoryPath
  $('libraryPath').querySelector('button').disabled=!canGoUp
  for(const entry of entries){
    item(entry.name,entry.project?'select':'browse',entry.project?'project':'folder',entry.relative,entry.path===current)
  }
  if(!entries.length)target.append(el('p','sideText',t('Noch keine Projekte in diesem Ordner.','No projects in this folder yet.')))
  if(truncated)target.append(el('p','sideText',t('Nur ein Teil des Ordners ist sichtbar. Öffne das gesuchte Projekt direkt.','Showing part of this folder. Use Open to choose a project directly.')))
}

function date(iso) {return new Date(iso).toLocaleString(document.documentElement.lang,{dateStyle:'medium',timeStyle:'medium'})}
function size(n) {return n>=1048576?(n/1048576).toFixed(1)+' MiB':Math.ceil(n/1024)+' KiB'}

export function historyList(state){
  const list=el('div','versionList')
  for(const entry of state.history){
    const row=el('div','row')
    row.dataset.id=entry.id
    row.append(el('strong','flex',date(entry.time)))
    if(entry.id===state.current)row.append(el('small','current',t('Aktuell','Current')))
    row.append(action(t('Ansehen','Preview'),'preview','score'))
    list.append(row)
  }
  const items=state.history.length?[
    el('p','',t('Wähle einen Stand aus, um ihn anzusehen oder wiederherzustellen.','Preview a version before restoring it.')),
    list,action(t('Verlauf löschen …','Delete history…'),'clear',null,'danger')
  ]:[el('p','',t('Noch keine gesicherten Stände.','No saved versions yet.'))]
  modal(t('Verlauf','History'),items,'versionsDialog')
}

export function preview(id,state,pages){
  const urls=pages.map(imageURL)
  const buttons=el('div','previewActions')
  buttons.dataset.id=id
  buttons.append(action(t('Zurück','Back'),'history','undo'),el('div','flex'),action(t('Als Kopie sichern','Save a copy'),'recover','copy','outline'))
  if(state.current && state.current!==id){
    const restore=action(t('Diesen Stand übernehmen','Restore this version'),'restore',null,'primary')
    restore.dataset.hash=state.hash
    buttons.append(restore)
  }
  const images=urls.map(url=>{const img=el('img');img.src=url;img.loading='lazy';return img})
  const entry=state.history.find(item=>item.id===id)
  modal(entry?date(entry.time):t('Vorschau','Preview'),[buttons,...images],'wide historyPreview',()=>urls.forEach(u=>URL.revokeObjectURL(u)))
}

export function takeLabels(doc){
  for(const node of document.querySelectorAll('.take [data-hash]')){
    node.textContent=!doc?.hash?t('Partitur fehlt','Score unavailable'):
      node.dataset.hash===doc.hash?t('Aktuelle Partitur','Matches current score'):t('Anderer Stand der Partitur','Different score version')
  }
}

export function assets(files,doc,stop){
  const list=el('div','assetList')
  const rows=files.filter(item=>item.relative.startsWith('exports/'))
  const clips=files.filter(item=>item.relative.startsWith('performances/') && /\.(wav|mp3)$/i.test(item.name))
  function row(item,isTake=false){
    const name=item.relative.split('/').slice(1).join('/')
    const r=el('div','row'+(isTake?' take':''))
    r.dataset.file=item.relative
    const label=el('strong','flex',isTake?date(item.take.created):name)
    label.title=item.relative
    if(isTake){
      const status=el('small')
      status.dataset.hash=item.take.hash
      label.append(status)
    }
    r.append(label,el('small','',(isTake?item.name.split('.').at(-1).toUpperCase()+' · ':'')+size(item.size)))
    if(/\.(wav|mp3)$/i.test(item.name))r.append(action(t('Abspielen','Play'),'listen','play','outline'))
    r.append(action(t('Zeigen','Reveal'),'reveal','folder'))
    list.append(r)
  }
  if(rows.length){
    list.append(el('span','label',t('Exporte','Exports')))
    for(const item of rows)row(item)
  }
  if(clips.length){
    list.append(el('span','label',t('Aufnahmen','Recordings')))
    for(const clip of clips.reverse())row(clip,!!clip.take)
  }
  if(!clips.length&&!rows.length)list.append(el('p','',t('Hier findest du deine exportierten Dateien und archivierten Aufnahmen.','Your exported files and archived recordings will appear here.')))
  const player=el('div');player.id='clipPlayer'
  modal(t('Exporte und Aufnahmen','Exports and recordings'),[player,list,action(t('Exportieren …','Export…'),'export','download','outline')],'wide assets',stop)
  takeLabels(doc)
}
