import {$,el,t} from './ui.js'
import {drumKit} from './drum-kit.js'

const groups=[
  ['kit','Standard','Main kit',drumKit.filter(d=>d.key).sort((a,b)=>a.key.localeCompare(b.key)).map(d=>d.value)],
  ['drums','Trommeln','Drums','bda ss hc sne toml tomml tommh tomfh'.split(' ')],
  ['metal','Becken & Metall','Cymbals & metal','hhp cymcb cymrb cymch cyms rb tamb cb'.split(' ')],
  ['latin','Latin','Latin','boh bol cghm cgho cgl timh timl vibs'.split(' ')],
  ['effects','Glocken & Effekte','Bells & effects','agh agl trim trio whs whl cuim cuio'.split(' ')],
  ['wood','Holz & Shaker','Wood & shakers','cab mar cl wbh wbl guis guil'.split(' ')]
]
const dock=$('pianoDock'),controls=$('drumControls'),pads=$('drumPads')
const group=el('select'),search=el('input'),replace=el('button'),readout=el('output'),hint=el('span')
const empty=el('p','noDrums'),rows=[],byDrum=new Map(),byMidi=new Map(),held=new Set()
const normalize=s=>s.toLowerCase().normalize('NFD').replace(/\p{M}|[-\s]/gu,'')
const name=d=>t(d.de,d.en)
let visible=[],tabStop,language,current,selected,selectedHead,writing=false,adding=false,replacing=false

function labels(){
  const all=t('Alle Pads','All pads')+' · '+drumKit.length
  const previous=group.value
  group.replaceChildren(new Option(all,'all'))
  for(const {id,de,en,row} of rows){
    const text=t(de,en)
    group.add(new Option(text,id))
    row.querySelector('h3').textContent=text
    row.setAttribute('aria-label',text)
  }
  group.value=previous||'all'
  group.setAttribute('aria-label',t('Instrumentengruppe','Instrument group'))
  search.placeholder=t('Instrument suchen','Find instrument')
  search.setAttribute('aria-label',search.placeholder)
  search.title=t('Name, Kürzel oder MIDI-Nummer','Name, abbreviation or MIDI number')
  empty.textContent=t('Kein Instrument gefunden.','No instrument found.')
  replace.textContent=t('Ersetzen','Replace')
  for(const {drum,button} of byDrum.values()){
    button.lastChild.textContent=name(drum)
    button.title=[name(drum),drum.value,'MIDI '+drum.midi,drum.key?.toUpperCase()].filter(Boolean).join(' · ')
    button.setAttribute('aria-label',name(drum)+' · MIDI '+drum.midi)
  }
}

function describe(){
  const drum=byDrum.get([...held].at(-1)||current)?.drum
  readout.textContent=drum?name(drum):t('Schlagzeug','Drum kit')
  readout.classList.toggle('held',!!held.size)
  readout.title=readout.textContent
  hint.textContent=adding?t('Schlag ergänzen','Add a hit'):replacing?t('Neuen Schlag wählen','Choose replacement'):
    (writing?t('Eingabe','Write'):t('Vorhören','Preview'))+(current?t(' · ⇧ ergänzen',' · ⇧ add'):'')
  replace.setAttribute('aria-pressed',String(replacing))
  const target=byDrum.get(current)?.drum
  replace.title=replacing?t('Zurück zum Vorhören','Return to preview'):
    target?t(name(target)+' mit dem nächsten Klick ersetzen','Replace '+name(target)+' with the next click'):''
}

function stopAt(button){
  if(tabStop)tabStop.tabIndex=-1
  tabStop=button
  if(button)button.tabIndex=0
}

function filter(){
  const words=search.value.trim().split(/\s+/).map(normalize).filter(Boolean)
  if(words.length)group.value='all'
  pads.classList.toggle('searching',!!words.length)
  visible=[]
  for(const {row,id,items} of rows){
    const show=group.value==='all'||group.value===id
    for(const {button,terms} of items){
      button.hidden=!show||!words.every(word=>terms.includes(word))
      if(!button.hidden)visible.push(button)
    }
    row.hidden=!items.some(({button})=>!button.hidden)
  }
  empty.hidden=!!visible.length
  stopAt(visible.find(b=>b.dataset.drum===current)||visible[0])
  pads.scrollTop=0
}

function navigate(e,button,play){
  if(e.metaKey||e.ctrlKey||e.altKey||e.isComposing)return
  const n=visible.indexOf(button)
  const width=Number(getComputedStyle(pads).getPropertyValue('--drum-columns'))
  const target={ArrowLeft:n-1,ArrowRight:n+1,ArrowUp:n-width,ArrowDown:n+width,Home:0,End:visible.length-1}[e.key]
  const hit=e.key==='Enter'||e.key===' '
  if(!hit&&target==null)return
  e.preventDefault()
  e.stopPropagation()
  if(hit){
    if(!e.repeat)play(button,e.shiftKey)
  }else visible[Math.max(0,Math.min(target,visible.length-1))]?.focus()
}

export function initDrums({onPad}){
  group.id='drumGroup'
  search.id='drumSearch'
  search.type='search'
  search.spellcheck=false
  replace.id='drumReplace'
  readout.id='drumReadout'
  readout.setAttribute('aria-live','off')
  hint.id='drumHint'
  controls.append(group,search,readout,hint,replace)
  for(const field of [group,search])field.setAttribute('aria-controls',pads.id)
  const focusScore=()=>$('pages').focus({preventScroll:true})
  group.onchange=()=>{search.value='';filter();focusScore()}
  search.oninput=filter
  search.onkeydown=e=>{
    if(e.isComposing||!['Escape','ArrowDown','Enter'].includes(e.key))return
    e.stopPropagation()
    e.preventDefault()
    if(e.key==='Escape'){
      search.value=''
      replacing=false
      describe()
      filter()
      focusScore()
    }else if(e.key==='Enter'&&visible.length===1&&!e.repeat){
      play(visible[0],e.shiftKey)
      focusScore()
    }else visible[0]?.focus()
  }
  replace.onclick=()=>{
    replacing=!replacing
    describe()
    focusScore()
  }

  function play(button,shift){
    if(button.disabled||button.hidden)return
    // Replace is a single explicit action. Further clicks audition again.
    const change=replacing&&!shift
    replacing=false
    describe()
    onPad(button.dataset.drum,shift,change)
  }
  for(const [id,de,en,values] of groups){
    const row=el('div','drumRow'),items=[]
    row.setAttribute('role','group')
    row.append(el('h3'))
    for(const value of values){
      const drum=drumKit.find(d=>d.value===value)
      const button=el('button'),top=el('span','drumMeta')
      button.type='button'
      button.dataset.drum=value
      button.dataset.midi=drum.midi
      button.tabIndex=-1
      if(drum.key){
        top.append(el('kbd','',drum.key.toUpperCase()))
        button.setAttribute('aria-keyshortcuts',drum.key)
      }
      top.append(el('span','',drum.midi))
      button.append(top,el('span','drumName'))
      button.onmousedown=e=>{if(e.button===0)e.preventDefault()}
      button.onclick=e=>{focusScore();play(button,e.shiftKey)}
      button.onkeydown=e=>navigate(e,button,play)
      button.onfocus=()=>stopAt(button)
      const terms=[value,drum.de,drum.en,String(drum.midi),value==='bd'?'kick':''].map(normalize).join(' ')
      const entry={button,drum,terms}
      byDrum.set(value,entry)
      byMidi.set(drum.midi,entry)
      items.push(entry)
      row.append(button)
    }
    rows.push({row,id,de,en,items})
    pads.append(row)
  }
  empty.setAttribute('role','status')
  pads.append(empty)
}

export function heldDrum(midi,velocity){
  const item=byMidi.get(midi)
  if(!item||pads.hidden)return
  const {drum,button}=item
  held.delete(drum.value)
  if(velocity)held.add(drum.value)
  button.classList.toggle('held',!!velocity)
  describe()
}

export function updateDrums({event,head=0,input,enabled,add=false}){
  const show=Array.isArray(event?.drums),opening=pads.hidden
  dock.classList.toggle('drumMode',show)
  controls.hidden=pads.hidden=!show
  if(!show){
    if(!opening){
      for(const value of held)byDrum.get(value).button.classList.remove('held')
      held.clear()
      replacing=false
      current=selected=null
      search.value=''
      group.value='all'
    }
    return
  }
  dock.setAttribute('aria-label',t('Schlagzeug','Drum kit'))
  if(language!==t('de','en')){
    language=t('de','en')
    labels()
  }
  const previous=current
  current=event.drums[head]
  writing=!!input
  adding=add&&!!current
  replace.hidden=writing||adding||!current
  replace.disabled=!enabled
  if(replace.hidden||!enabled||selected!==event||selectedHead!==head)replacing=false
  selected=event
  selectedHead=head
  for(const [value,{button}] of byDrum){
    button.disabled=!enabled
    button.setAttribute('aria-pressed',String(event.drums.includes(value)))
    button.classList.toggle('head',current===value)
    if(current===value)button.setAttribute('aria-current','true')
    else button.removeAttribute('aria-current')
  }
  if(opening)filter()
  if(current&&(opening||current!==previous)&&!pads.contains(document.activeElement)){
    const button=byDrum.get(current)?.button
    if(button&&!button.hidden){
      stopAt(button)
      button.scrollIntoView({block:'nearest',inline:'nearest'})
    }
  }
  describe()
}
