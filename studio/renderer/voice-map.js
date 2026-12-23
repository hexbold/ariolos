import {el,changeIcon,t,modal,dismiss} from './ui.js'
import {rangeLabel} from './measure-range.js'

const voice=n=>t('Stimme ','Voice ')+n
const numbers=[1,2,3,4]

// A clipboard range stores the coordinates, not the events. Resolve it
// against the current grid and count the voices of each written bar.
function blockInfo(grid,block){
  if(!block)return
  const {start,end,top,bottom,bar,endBar,streams}=block
  if(![start,end,top,bottom].every(Number.isSafeInteger)||start>end||top>bottom||
      !Array.isArray(streams)||!streams.length)return
  const range=grid.select({k:start,row:top},{k:end,row:bottom})
  if(!range||range.bar!==bar||range.endBar!==endBar||range.streams.length!==streams.length||
      streams.some((s,i)=>s!==range.streams[i]))return
  const counts=new Map()
  function count({stream,bar,voiceCount,voice}){
    const key=stream+'.'+bar
    counts.set(key,Math.max(counts.get(key)||0,voiceCount??voice??1))
  }
  range.events.forEach(count)
  // A staff of spacers may have no printed event to carry voiceCount.
  const labels=new Set(grid.labels.slice(start,end+1)),names=new Set(streams)
  for(const rest of grid.hiddenRests||[])if(names.has(rest.stream)&&labels.has(rest.bar))count(rest)
  const known=counts.size===labels.size*names.size
  let common=4,maximum=0
  for(const n of counts.values()){
    common=Math.min(common,n)
    maximum=Math.max(maximum,n)
  }
  return {range,known,common,maximum,drums:range.events.some(e=>e.drums)}
}

function problem(source,target,overlap,operation,voices){
  if(!source||!target||source.range.end-source.range.start!==target.range.end-target.range.start||
      source.range.streams.length!==target.range.streams.length)
    return t('Wähle gleich viele Takte und Notenzeilen für Quelle und Ziel.',
      'Choose the same number of bars and staves at the source and destination.')
  if(!voices){
    if(!overlap)return ''
    if(source.drums||target.drums||!source.known)return t(
      'Die Taktbereiche überlappen sich. Wähle einen Zielbereich außerhalb der Quelle.',
      'These bars overlap. Choose a destination outside the source range.')
    return t('Die Taktbereiche überlappen sich. Wähle unterschiedliche Stimmen für Quelle und Ziel.',
      'These bars overlap. Select different source and destination voices.')
  }
  if(!voices.length)return t('Wähle mindestens eine Stimme aus.','Select at least one voice.')
  const targets=new Set(voices.map(v=>v.to))
  if(targets.size!==voices.length)return t('Wähle für jede Stimme ein eigenes Ziel.',
    'Select a different destination for each voice.')
  if(overlap&&voices.some(v=>targets.has(v.from)))return t(
    'In überlappenden Takten darf eine Stimme nicht zugleich Quelle und Ziel sein.',
    'In overlapping bars, a voice cannot be both a source and a destination.')
  if(!target.known)return ''
  const highest=Math.max(...targets)
  if(operation==='exchange'&&highest>target.common)return t(
    voice(highest)+' muss zum Tauschen in allen Zieltakten vorhanden sein.',
    voice(highest)+' must exist in every destination bar for an exchange.')
  for(let n=target.common+1;n<highest;n++)if(!targets.has(n))return t(
    'Am Ziel fehlt '+voice(n)+'. Neue Stimmen müssen lückenlos aufeinanderfolgen.',
    voice(n)+' is missing at the destination. Create new voices without gaps.')
  return ''
}

function checkbox(id,label){
  const check=el('input')
  check.id=id
  check.type='checkbox'
  check.checked=true
  label.append(check)
  return check
}

export function voiceMapDialog({grid,source,destination,operation,review,errorText}){
  const a=blockInfo(grid,source),b=blockInfo(grid,destination)
  const overlap=a&&b&&source.start<=destination.end&&destination.start<=source.end&&
    source.streams.some(s=>destination.streams.includes(s))
  const form=el('form','settingsForm voiceMapForm')
  const route=el('div','voiceMapRoute')
  const endpoint=(block,caption)=>{
    const cell=el('div'),label=block?rangeLabel(grid,block.range):'–'
    cell.title=label
    cell.append(el('span','label',caption),el('strong','',label))
    return cell
  }
  const arrow=el('span','voiceMapArrow')
  route.append(endpoint(a,t('Quelle','Source')),arrow,endpoint(b,t('Ziel','Destination')))
  const options=el('div','voiceMapOptions'),whole=el('label')
  const all=checkbox('voiceMapAll',whole)
  whole.append(t('Alle Stimmen wie notiert','All voices as written'))
  const mode=el('select')
  mode.id='voiceMapOperation'
  mode.setAttribute('aria-label',t('Aktion','Action'))
  mode.append(new Option(t('Einsetzen','Paste'),'place'),new Option(t('Verschieben','Move'),'move'),
    new Option(t('Tauschen','Exchange'),'exchange'))
  mode.value=operation
  options.append(whole,mode)

  const list=el('div','voiceMapPairs'),rows=[]
  const drums=a?.drums||b?.drums
  all.disabled=!a?.known||!b||drums
  list.hidden=all.disabled
  if(!all.disabled)for(const from of numbers.slice(0,a.maximum)){
    const row=el('div','voiceMapPair'),label=el('label'),target=el('select')
    const check=checkbox('voiceMapFrom'+from,label)
    label.append(voice(from))
    if(from>a.common){
      check.checked=false
      check.disabled=true
      label.append(el('small','',t('Nicht durchgehend','Some bars only')))
    }
    target.id='voiceMapTo'+from
    target.setAttribute('aria-label',t('Ziel für ','Destination for ')+voice(from))
    for(const n of numbers)target.append(new Option(voice(n),String(n)))
    target.value=String(from)
    const direction=el('span','voiceMapArrow')
    row.append(label,direction,target)
    list.append(row)
    rows.push({row,from,check,target,direction})
  }

  const hint=el('small','voiceMapHint'),error=el('div','errorText')
  error.id='voiceMapError'
  error.setAttribute('role','alert')
  const controls=el('div','settingControls')
  const next=el('button','primary',t('Vorschau','Preview')),cancel=el('button','',t('Abbrechen','Cancel'))
  next.id='voiceMapReview'
  cancel.id='voiceMapCancel'
  cancel.type='button'
  cancel.onclick=dismiss
  controls.append(cancel,next)
  form.append(route,options,list,hint,error,controls)
  const mapping=()=>all.checked?undefined:rows.filter(r=>r.check.checked).map(r=>({from:r.from,to:Number(r.target.value)}))
  function update(){
    const swap=mode.value==='exchange',symbol=swap?'switch':'arrow'
    changeIcon(arrow,symbol)
    const voices=mapping()
    for(const {row,check,target,direction} of rows){
      target.disabled=!check.checked
      changeIcon(direction,symbol)
      const duplicate=check.checked&&voices?.filter(v=>v.to===Number(target.value)).length>1
      row.classList.toggle('invalid',!!duplicate)
      target.setAttribute('aria-invalid',String(!!duplicate))
      for(const option of target.options){
        const n=Number(option.value)
        const extra=b.known&&n>b.common
        option.textContent=voice(n)+(extra?(swap?t(' · fehlt',' · missing'):t(' · neu',' · new')):'')
      }
    }
    hint.textContent=drums?t('Schlagzeug lässt sich nur mit ganzen Takten übertragen.',
      'For percussion, transfer complete bars only.'):
      all.disabled?t('Die einzelnen Stimmen lassen sich hier nicht sicher bestimmen.',
        'The individual voices could not be identified here.'):
      all.checked?t('Ändere eine Zeile, um nur bestimmte Stimmen zu übertragen.',
        'Change a row to transfer individual voices.'):
      swap?t('Nur die gewählten Stimmen tauschen die Plätze.','Only the selected voices will be exchanged.'):
      t('Alle anderen Stimmen bleiben erhalten.','All other voices stay in place.')
    error.textContent=problem(a,b,overlap,mode.value,voices)
    next.disabled=!!error.textContent
  }
  form.onchange=e=>{
    if(e.target===all&&all.checked){
      for(const {check,from,target} of rows){
        check.checked=!check.disabled
        target.value=String(from)
      }
    }else if(list.contains(e.target))all.checked=false
    update()
  }
  form.onkeydown=e=>{
    if((e.metaKey||e.ctrlKey)&&e.key==='Enter'&&!e.isComposing){
      e.preventDefault()
      if(!e.repeat)next.click()
    }
  }

  let version=0
  function show(){
    version++
    modal(t('Stimmen zuordnen','Map voices'),[form],'scoreSettings voiceMapDialog')
    form.inert=false
    update()
    if(version>1&&!next.disabled)next.focus()
    else if(!all.disabled)all.focus()
    else mode.focus()
  }
  form.onsubmit=async e=>{
    e.preventDefault()
    if(form.inert||next.disabled)return
    const current=version
    const active=()=>current===version&&form.isConnected&&!!form.closest('dialog')?.open
    if(!active())return
    form.inert=true
    error.textContent=''
    try{await review(mode.value,mapping(),show,active)}
    catch(e){if(active())error.textContent=errorText(e)}
    finally{if(active())form.inert=false}
  }
  show()
}
