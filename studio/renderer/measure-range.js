import {$,el,t,modal,dismiss} from './ui.js'
import {field} from './settings.js'
import {filteredHeads} from './pick-list.js'

const rowName=({name,number})=>(({upper:t('Oben','Upper'),lower:t('Unten','Lower'),melody:t('Melodie','Melody')})[name]||name)+(number?' · '+number:'')
const label=bar=>bar==='0'?t('Auftakt','Pickup'):t('Takt ','Bar ')+bar
const staffCount=n=>n+t(n===1?' Zeile':' Zeilen',n===1?' staff':' staves')
export function barName({bar,endBar}){
  return bar===endBar?label(bar):t('Takte ','Bars ')+bar+'–'+endBar
}
export function rangeLabel(grid,range){
  return barName(range)+' · '+(range.top===range.bottom?rowName(grid.rows[range.top]):staffCount(range.bottom-range.top+1))
}

function band({staff,box,page,bar,stream},cls){
  const node=el('div',cls)
  node.dataset.bar=bar
  node.dataset.stream=stream
  const pct=n=>n*100+'%'
  Object.assign(node.style,{left:pct(box.left),width:pct(box.width),top:pct(staff.y-staff.space),
    height:pct(staff.space*6)})
  $('pages').children[page]?.append(node)
  return node
}
export const hoverBar=e=>band(e,'measureHover')
// Keep the current selection, clipboard and toolbar intact until release.
export function draftBars(grid,cell){
  const base=grid.corner(cell),nodes=[]
  let last,selection
  function clear(){
    while(nodes.length)nodes.pop().remove()
    last=selection=null
  }
  function move(page,x,y){
    const here=grid.at(page,x,y)
    if(here===last)return selection
    clear()
    if(!here)return
    last=here
    const range=grid.select(base,grid.corner(here))
    if(!range?.events.length)return
    for(const {event,edge} of range.bands){
      const node=band(event,'measureDraft')
      if(edge)node.dataset.label=rangeLabel(grid,range)
      nodes.push(node)
    }
    selection=range
    return range
  }
  return {move,clear}
}
export function drawBars(grid,range,clip,tool,scroll,part=false){
  for(const node of $('pages').querySelectorAll('.measureBand'))node.remove()
  $('measureActions').hidden=$('measureTools').hidden=!range
  if(!range)return
  let cursor
  for(const {event,edge} of range.bands){
    const node=band(event,'measureBand')
    if(edge){cursor=node;node.dataset.edge=''}
  }
  if(scroll)cursor?.scrollIntoView({block:'nearest',inline:'nearest'})
  const name=rangeLabel(grid,range)
  $('measureName').textContent=name
  tool('chooseBars').title=name+t(' · Bereich anpassen',' · Adjust selection')
  const complete=grid.complete&&range.top===0&&range.bottom===grid.rows.length-1
  const pitched=!range.partial&&range.events.some(e=>e.pitches.length)
  tool('barArrange').hidden=grid.rows.length<2
  tool('barFilter').disabled=!range.events.some(e=>!e.drums&&e.pitches.length)
  tool('barRaise').disabled=tool('barLower').disabled=!pitched
  tool('barVoiceMap').hidden=tool('exchange').hidden=tool('barPaste').hidden=!clip?.streams
  tool('barPaste').querySelector('.caption').textContent=clip?.cut?t('Verschieben','Move'):t('Einsetzen','Paste')
  tool('barRepeat').disabled=range.end+(range.end-range.start+1)>=grid.labels.length
  tool('allRows').hidden=complete||!grid.complete
  tool('barTranspose').hidden=!complete||part
  tool('barTranspose').disabled=!range.events.some(e=>!e.drums&&e.bar===range.bar&&e.key)
  tool('insertBars').disabled=!grid.complete
  tool('joinBars').disabled=!complete||range.bar==='0'||range.start===range.end
  tool('duplicateBars').disabled=!complete||range.bar==='0'
  tool('removeBars').disabled=!complete||range.bar==='0'||range.end-range.start+1>=grid.labels.filter(b=>b!=='0').length
}

function menu(entries,value){
  const node=el('select')
  for(const [v,s] of entries)node.add(new Option(s,String(v)))
  node.value=String(value)
  return node
}
export function filterNotes(index,grid,range,select){
  const form=el('form','settingsForm')
  form.id='headFilter'
  const summary=el('div','passageOrigin',rangeLabel(grid,range))
  const notes=range.events.filter(e=>!e.drums&&e.pitches.length)
  const streams=new Set(notes.map(e=>e.stream))
  const voices=new Set(notes.map(e=>e.voice||1))
  function check(container,name,value,text){
    const label=el('label'),input=el('input')
    input.type='checkbox'
    input.name=name
    input.value=String(value)
    input.checked=true
    label.append(input,el('span','',text))
    container.append(label)
    return input
  }
  function group(title){
    const section=el('div','filterGroup')
    section.setAttribute('role','group')
    section.setAttribute('aria-label',title)
    section.append(el('strong','',title))
    return section
  }
  const staffGroup=group(t('Notenzeilen','Staves')),staves=el('div','filterStaves')
  const staffBoxes=[]
  for(const row of grid.rows.slice(range.top,range.bottom+1)){
    if(!row.streams.some(id=>streams.has(id)))continue
    const box=check(staves,'filterStaff',row.streams[0],rowName(row))
    staffBoxes.push({box,row})
  }
  const all=el('button')
  all.type='button'
  all.onclick=()=>{
    const enable=staffBoxes.some(({box})=>!box.checked)
    for(const {box} of staffBoxes)box.checked=enable
    refresh()
  }
  all.hidden=staffBoxes.length<2
  staffGroup.append(all,staves)
  const voiceGroup=group(t('Stimmen','Voices'))
  const voiceBoxes=[...voices].sort().map(v=>check(voiceGroup,'filterVoice',v,t('Stimme ','Voice ')+v))
  voiceGroup.hidden=voices.size===1
  const position=menu([
    ['all',t('Alle Akkordtöne','All chord tones')],['top',t('Oberster Ton','Top note')],
    ['second',t('Zweithöchster Ton','Second from top')],['inner',t('Innentöne','Inner notes')],
    ['bottom',t('Unterster Ton','Bottom note')]
  ],'all')
  const chord=field('headPosition',t('Im Akkord','Within chords'),position)
  position.id=chord.querySelector('label').htmlFor='headPosition'
  const singleRow=el('div','filterGroup')
  const single=check(singleRow,'includeSingles','1',t('Einzelnoten einschließen','Include single notes'))
  single.id='headSingles'
  const hasChords=notes.some(e=>e.pitches.length>1)
  chord.hidden=!hasChords
  singleRow.hidden=!hasChords||!notes.some(e=>e.pitches.length===1)
  const actions=el('div','settingControls'),total=el('strong')
  total.id='headTotal'
  total.setAttribute('role','status')
  const cancel=el('button','',t('Abbrechen','Cancel')),apply=el('button','primary',t('Auswählen','Select'))
  cancel.type='button'
  cancel.onclick=dismiss
  apply.id='headApply'
  actions.append(total,cancel,apply)
  function refresh(){
    const included=staffBoxes.filter(({box})=>box.checked)
    all.textContent=included.length===staffBoxes.length?t('Alle abwählen','Clear all'):t('Alle auswählen','Select all')
    const chosen=filteredHeads(index,range.events,{
      streams:included.flatMap(({row})=>row.streams),voices:voiceBoxes.filter(b=>b.checked).map(b=>+b.value),
      position:position.value,includeSingles:single.checked
    })
    const n=chosen?.length||0
    total.textContent=n+t(n===1?' Ton':' Töne',n===1?' note':' notes')
    apply.disabled=!n
    return chosen
  }
  form.onchange=refresh
  form.onsubmit=e=>{
    e.preventDefault()
    const list=refresh()
    if(!list?.length)return
    dismiss()
    select(list)
  }
  form.append(summary,staffGroup,voiceGroup,chord,singleRow)
  if(range.partial||range.events.some(e=>e.drums))
    form.append(el('small','',t('Nur gedruckte Notenköpfe mit Tonhöhe werden ausgewählt.','Only printed pitched noteheads are selected.')))
  form.append(actions)
  refresh()
  modal(t('Noten filtern','Filter notes'),[form],'scoreSettings')
  staffBoxes[0]?.box.focus()
}
function formDialog(title,children,submitLabel,onSubmit){
  const form=el('form','settingsForm measureForm'),actions=el('div','settingControls')
  const cancel=el('button','',t('Abbrechen','Cancel')),save=el('button','primary',submitLabel)
  cancel.type='button'
  cancel.onclick=dismiss
  save.id='measureSubmit'
  actions.append(cancel,save)
  form.append(...children,actions)
  form.onsubmit=e=>{e.preventDefault();dismiss();onSubmit()}
  modal(title,[form],'scoreSettings')
  form.querySelector('select,input')?.focus()
}

export function selectBars(grid,range,choose){
  const bars=grid.labels.map((b,k)=>[k,label(b)])
  const staves=grid.rows.map((r,i)=>[i,rowName(r)])
  const from=menu(bars,range.start),to=menu(bars,range.end)
  const top=menu(staves,range.top),bottom=menu(staves,range.bottom)
  const fields=el('fieldset')
  fields.append(field('barFrom',t('Von','From'),from),field('barTo',t('Bis einschließlich','Through'),to))
  if(staves.length>1)fields.append(field('rowFrom',t('Erste Notenzeile','First staff'),top),
    field('rowTo',t('Letzte Notenzeile','Last staff'),bottom))
  for(const [a,b] of [[from,to],[top,bottom]]){
    a.onchange=()=>{if(+a.value>+b.value)b.value=a.value}
    b.onchange=()=>{if(+b.value<+a.value)a.value=b.value}
  }
  const hint=el('small','settingHint',t('Ziehe von einer freien Stelle zwischen den Notenlinien bis zum letzten Takt. Mit ⇧ und den Pfeiltasten erweiterst du die Auswahl.',
    'Drag from an empty spot inside the staff to the last bar. Hold Shift and use the arrow keys to extend the selection.'))
  const all=el('button','',t('Alle Takte und Zeilen','All measures and staves'))
  all.type='button'
  all.id='selectAllMeasures'
  all.onclick=()=>{
    from.value=top.value='0'
    to.value=String(bars.length-1)
    bottom.value=String(staves.length-1)
    from.focus()
  }
  formDialog(t('Taktbereich','Measure range'),[fields,all,hint],t('Auswählen','Select'),
    ()=>choose({k:+from.value,row:+top.value},{k:+to.value,row:+bottom.value}))
}

export function insertBars(range,preview,initial){
  const fields=el('fieldset')
  const count=el('input')
  Object.assign(count,{type:'number',min:1,max:128,required:true,value:initial?.count??1})
  const choices=[['insert',t('Nach ','After ')+label(range.endBar)]]
  if(range.bar!=='0')choices.push(['insertBefore',t('Vor ','Before ')+label(range.bar)])
  choices.push(['start',t('Vor Takt 1','Before bar 1')],['append',t('Am Ende','At end')])
  const position=menu(choices.filter(([id])=>id!=='start'||range.bar!=='1'),initial?.id??'insert')
  fields.append(field('barPosition',t('Position','Position'),position),field('barCount',t('Anzahl','Count'),count))
  const hint=el('small','settingHint',t('Die neuen Takte beginnen in allen Notenzeilen mit Pausen.',
    'New measures begin with rests on all staves.'))
  const submit=()=>{
    const id=position.value
    const operation=id==='start'?'insertBefore':id
    const bar=id==='start'?'1':id==='insertBefore'?range.bar:range.endBar
    const n=Number(count.value)
    preview({action:'bars',operation,bar,count:n},n+t(n===1?' Takt':' Takte',n===1?' measure':' measures')+' · '+position.selectedOptions[0].text,
      ()=>insertBars(range,preview,{id,count:n}))
  }
  formDialog(t('Takte einfügen','Insert measures'),[fields,hint],t('Vorschau','Preview'),submit)
  count.focus()
  count.select()
}
