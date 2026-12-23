import {$,el,t} from './ui.js'
import {displayPitch,pianoPitch,unpack} from './notation.js'

const dock=$('pianoDock'),scroll=$('pianoScroll'),keys=$('pianoKeys')
const left=$('pianoLeft'),right=$('pianoRight'),mode=$('pianoInput')
const notes=new Map(),middle=60,octave=12
let hovered,tabStop,selection='',spelling,lastPitch

function name(pitch){
  const n=displayPitch(pitch)
  return t(n.replace(/^B(♭?)/,(_,flat)=>flat?'B':'H'),n)
}

function readout(){
  const focused=keys.contains(document.activeElement)?document.activeElement:null
  const label=(hovered||focused)?.getAttribute('aria-label')||selection
  if($('pianoReadout').textContent!==label)$('pianoReadout').textContent=label
}
function arrows(){
  left.disabled=scroll.scrollLeft<=.5
  right.disabled=scroll.scrollLeft+scroll.clientWidth>=scroll.scrollWidth-.5
}
function show(key,center=false){
  if(!key)return
  // The accidental's layout position is its center, before CSS translation.
  const start=key.offsetLeft-(key.classList.contains('black')?key.offsetWidth/2:0)
  const end=start+key.offsetWidth
  if(center||start<scroll.scrollLeft||end>scroll.scrollLeft+scroll.clientWidth){
    scroll.scrollLeft=(start+end-scroll.clientWidth)/2
    arrows()
  }
}
function stopAt(key){
  if(tabStop)tabStop.tabIndex=-1
  key.tabIndex=0
  tabStop=key
}

// The keys form a single tab stop. Arrows move by a semitone or octave
// without transposing the selected note on the page.
function navigate(e,midi,onKey){
  const target={ArrowLeft:midi-1,ArrowRight:midi+1,ArrowDown:midi-octave,
    ArrowUp:midi+octave,Home:21,End:108}[e.key]
  const play=e.key==='Enter'||e.key===' '
  if(!play&&target==null)return
  e.stopPropagation()
  e.preventDefault()
  if(play){
    if(!e.repeat)onKey(midi,e.shiftKey)
    return
  }
  const key=notes.get(Math.min(108,Math.max(21,target)))
  show(key)
  key.focus({preventScroll:true})
}

export function heldKey(midi,velocity){
  const key=notes.get(midi)
  if(!key)return
  key.classList.toggle('held',!!velocity)
  if(velocity&&!dock.hidden)show(key)
}

export function initPiano({onKey,onToggle,onInput}){
  // Offset each pair and triplet slightly to give the naturals room near the fallboard.
  const offsets={1:-.09,3:.09,6:-.11,8:0,10:.11}
  let white=0
  for(let midi=21;midi<=108;midi++){
    const offset=offsets[midi%octave],black=offset!=null
    const key=el('button',black?'black':'white')
    key.type='button'
    key.tabIndex=-1
    key.dataset.midi=midi
    key.style.left=(white+(offset??0))*100/52+'%'
    if(!black)white++
    if(midi%octave===0)key.textContent=name(pianoPitch(midi))
    key.onpointerenter=()=>{hovered=key;readout()}
    key.onpointerleave=()=>{hovered=null;readout()}
    key.onfocus=()=>{stopAt(key);readout()}
    key.onblur=readout
    // Clicks leave the score focused for the next duration or arrow shortcut.
    key.onmousedown=e=>{if(e.button===0)e.preventDefault()}
    key.onclick=e=>onKey(midi,e.shiftKey)
    key.onkeydown=e=>navigate(e,midi,onKey)
    notes.set(midi,key)
    keys.append(key)
  }
  stopAt(notes.get(middle))
  $('pianoReadout').setAttribute('aria-live','off')
  $('pianoClose').onclick=()=>onToggle()
  $('pianoCenter').onclick=()=>show(notes.get(middle),true)
  left.onclick=()=>{scroll.scrollLeft-=keys.offsetWidth*7/52}
  right.onclick=()=>{scroll.scrollLeft+=keys.offsetWidth*7/52}
  mode.append(el('span','caption'))
  mode.onclick=()=>onInput()
  scroll.onscroll=arrows
  new ResizeObserver(arrows).observe(scroll)
}

export function updatePiano({visible,event,head=0,input,entryMode,label,add,enabled}){
  const opening=dock.hidden&&visible
  dock.hidden=!visible
  if(!visible){hovered=null;return}
  dock.setAttribute('aria-label',t('Klaviatur','Piano'))
  mode.disabled=!enabled
  mode.setAttribute('aria-pressed',String(!!input))
  mode.title=input?t('Zur Auswahl wechseln · N','Switch to selection · N'):t('Noten eingeben · N','Enter notes · N')
  mode.setAttribute('aria-label',mode.title)
  mode.querySelector('.caption').textContent=label
  $('pianoHint').textContent=!enabled?t('Note oder Pause auswählen','Select a note or rest')
    :add?t('Akkordton wählen','Choose a chord tone')
    :entryMode==='repitchInput'?t('Ton ersetzen · Rhythmus bleibt erhalten','Replace pitch · keep rhythm')
    :entryMode==='rhythmInput'?t('Vorhören · mit 1–7 schreibst du den Rhythmus','Preview · 1–7 write rhythm')
    :entryMode==='insertInput'?t('Folgetöne rücken weiter · ⇧ für Akkord','Shift music forward · ⇧ for chord')
    :input?t('Noten setzen · ⇧ für Akkord','Enter notes · ⇧ for chord')
    :t('Vorhören · ⇧ für Akkord','Preview · ⇧ for chord')

  const pitches=event?.pitches||[],chord=pitches.map(p=>unpack(p).midi)
  const current=chord[head],signature=t('de','en')+pianoPitch(61,event?.key)
  for(const [midi,key] of notes){
    if(signature!==spelling){
      const label=name(pianoPitch(midi,event?.key))
      key.setAttribute('aria-label',label)
      key.title=label
    }
    key.disabled=!enabled
    const selected=String(chord.includes(midi))
    if(key.getAttribute('aria-pressed')!==selected)key.setAttribute('aria-pressed',selected)
    key.classList.toggle('head',midi===current)
  }
  spelling=signature
  selection=pitches.map(name).join(' · ')
  $('pianoReadout').title=selection
  readout()
  if(opening)show(notes.get(middle),true)
  // Repainting pages or switching note values must not undo manual scrolling.
  if(current!=null&&(opening||current!==lastPitch)){
    const key=notes.get(current)
    if(key&&!keys.contains(document.activeElement))stopAt(key)
    show(key)
    lastPitch=current
  }
}
