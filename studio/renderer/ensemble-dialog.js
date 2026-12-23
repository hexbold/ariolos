import {dismiss,el,icon,modal,t} from './ui.js'

const families={
  winds:['Holzbläser','Woodwinds'],brass:['Blechbläser','Brass'],strings:['Streicher','Strings'],
  keys:['Tasteninstrumente','Keyboards'],percussion:['Schlagwerk','Percussion'],voices:['Gesang','Voices']
}
const fold=text=>text.toLowerCase().normalize('NFD').replace(/\p{M}/gu,'').replaceAll('ß','ss')
const localized=instrument=>t(instrument.de||instrument.name,instrument.name)

function control(tag,id){
  const node=el(tag)
  node.id='ensemble'+id
  return node
}
function button(id,title,symbol,caption=false){
  const node=control('button',id)
  node.type='button'
  node.title=title
  node.setAttribute('aria-label',title)
  if(symbol)node.append(icon(symbol))
  if(!symbol||caption)node.append(el('span','',title))
  return node
}
function field(title,node){
  const label=el('label','ensembleField',title)
  label.htmlFor=node.id
  label.append(node)
  return label
}

function library(catalog,add){
  const column=el('div','ensembleLibrary'),box=el('div','ensembleQuery')
  const search=control('input','Search'),list=control('div','Catalog')
  search.type='search'
  search.placeholder=t('Instrument suchen','Find instrument')
  search.setAttribute('aria-label',search.placeholder)
  search.setAttribute('aria-controls',list.id)
  search.autocomplete='off'
  search.spellcheck=false
  box.append(icon('navigate'),search)
  const empty=el('p','',t('Kein Instrument gefunden.','No instrument found.'))
  empty.setAttribute('role','status')
  const entries=[]
  for(const [key,names] of Object.entries(families)){
    const section=el('section')
    section.append(el('h3','label',t(...names)))
    for(const item of catalog.filter(d=>d.family===key)){
      const name=localized(item),row=el('button')
      row.type='button'
      row.dataset.instrument=item.instrument
      row.title=t(name+' hinzufügen','Add '+name)
      row.setAttribute('aria-label',row.title)
      row.append(el('span','',name),icon('plus'))
      row.onclick=()=>add(item)
      const umlauts=item.de?.replace(/[äöü]/gi,c=>c.normalize('NFD')[0]+'e')
      entries.push({row,terms:fold([item.instrument,item.name,item.de,umlauts,item.short,...names].join(' '))})
      section.append(row)
    }
    if(section.childElementCount>1)list.append(section)
  }
  list.append(empty)
  column.append(box,list)
  let visible
  function filter(){
    const words=fold(search.value.trim()).split(/\s+/)
    visible=[]
    for(const {row,terms} of entries){
      row.hidden=!words.every(word=>terms.includes(word))
      row.tabIndex=-1
      if(!row.hidden)visible.push(row)
    }
    for(const group of list.querySelectorAll('section'))group.hidden=!group.querySelector('button:not([hidden])')
    empty.hidden=!!visible.length
    if(visible.length)visible[0].tabIndex=0
    list.scrollTop=0
  }
  search.oninput=filter
  column.onkeydown=e=>{
    if(e.isComposing||e.metaKey||e.ctrlKey||!visible.length)return
    if(e.target===search&&e.key==='Enter'){
      e.preventDefault()
      if(!e.repeat&&search.value.trim()&&visible.length===1)visible[0].click()
      else visible[0].focus()
    }else if(e.key==='ArrowDown'||e.key==='ArrowUp'){
      e.preventDefault()
      const index=visible.indexOf(e.target)
      const next=e.key==='ArrowDown'?Math.min(index+1,visible.length-1):index-1
      if(index>=0)visible[index].tabIndex=-1
      if(next<0){visible[0].tabIndex=0;search.focus()}
      else{visible[next].tabIndex=0;visible[next].focus()}
    }
  }
  filter()
  return {column,search}
}

export function chooseEnsemble({parts,stream,catalog,preview,initial,error}){
  const originals=new Map(parts.map(p=>[p.id,p]))
  const instruments=new Map(catalog.map(p=>[p.instrument,p]))
  const sounds=new Map()
  for(const entry of catalog)if(entry.sound&&!sounds.has(entry.sound))sounds.set(entry.sound,localized(entry))

  // The draft is separate from the parsed parts and the last preview.
  // A two-staff instrument always occupies a single position.
  function draft(items){
    let group
    return items.map((item,i)=>{
      if(!i||!item.join)group=Symbol()
      const base=item.id?originals.get(item.id):instruments.get(item.instrument)
      return {id:item.id,instrument:item.instrument,kind:base.kind,group,
        name:item.name??'',short:item.short??'',sound:item.sound??base.sound??''}
    })
  }
  const before=draft(parts),rows=initial?draft(initial.parts):before.map(row=>({...row}))
  let selected=initial?.selected??parts.findIndex(p=>p.streams.includes(stream))
  if(!rows[selected])selected=0
  const joined=(i,list=rows)=>i>0&&list[i]?.group===list[i-1].group
  const describe=row=>row.name.trim()||sounds.get(row.sound)||row.id||row.instrument
  const removed=before.flatMap((row,index)=>rows.some(p=>p.id===row.id)?[]:[{row,index}])
  function serialize(list){
    return list.map((row,i)=>({
      ...(row.id?{id:row.id}:{instrument:row.instrument}),name:row.name,short:row.short,
      ...(row.kind!=='drum'&&{sound:row.sound}),join:joined(i,list)
    }))
  }
  const original=JSON.stringify(serialize(before))
  const editor=el('div','ensembleEditor'),bar=el('div','ensembleBar'),list=control('div','Parts')
  const title=el('h3'),up=button('Up',t('Nach oben','Move up'),'up')
  const down=button('Down',t('Nach unten','Move down'),'up')
  const remove=button('Remove',t('Entfernen','Remove'),'minus',true)
  remove.title=t('Nur leere Instrumente lassen sich entfernen.','Only empty parts can be removed.')
  bar.append(title,up,down,remove)
  list.setAttribute('role','listbox')
  list.setAttribute('aria-label',t('Reihenfolge in der Partitur','Score order'))
  const fields=el('div','ensembleFields')
  const name=control('input','Name'),short=control('input','Short'),sound=control('select','Sound')
  for(const input of [name,short]){
    input.autocomplete='off'
    input.spellcheck=false
  }
  name.maxLength=64
  short.maxLength=24
  const soundField=field(t('Klang','Sound'),sound)
  fields.append(field(t('Langname','Full name'),name),field(t('Kurzname','Short name'),short),soundField)
  const check=el('label','ensembleCheck'),join=control('input','Join'),previous=el('span')
  join.type='checkbox'
  check.append(join,previous)
  editor.append(bar,list,fields,check)

  const actions=el('div','ensembleActions'),note=el('small'),restore=button('Restore',t('Zurückholen','Restore'),'undo',true)
  const cancel=button('Cancel',t('Abbrechen','Cancel')),apply=button('Preview',t('Vorschau','Preview'),'arrow',true)
  apply.className='primary'
  cancel.onclick=dismiss
  apply.onclick=()=>{
    const change={action:'ensemble',parts:serialize(rows),remove:removed.map(({row})=>row.id),selected}
    dismiss()
    preview(change)
  }
  note.setAttribute('role','status')
  actions.append(note,restore,cancel,apply)

  let lastDraft
  function invalidLabel(row,key){
    const text=row[key],existing=originals.get(row.id)
    return text.length>(key==='name'?64:24)||!text.isWellFormed()||/["\\\p{Cc}]/u.test(text)||
      (!text.trim()&&(!existing||!!existing[key]))
  }
  function invalid(row){
    return invalidLabel(row,'name')||invalidLabel(row,'short')
  }
  function feedback(){
    const bad=rows.findIndex(invalid),draft=JSON.stringify(serialize(rows))
    // Keep the reported error while inspecting another row.
    if(lastDraft!==undefined&&lastDraft!==draft)error=''
    lastDraft=draft
    name.setAttribute('aria-invalid',String(invalidLabel(rows[selected],'name')))
    short.setAttribute('aria-invalid',String(invalidLabel(rows[selected],'short')))
    apply.disabled=bad!==-1||original===draft
    restore.hidden=!removed.length
    if(removed.length)restore.title=t('Zurückholen · ','Restore · ')+describe(removed.at(-1).row)
    note.classList.toggle('errorText',!!error||bad!==-1)
    note.textContent=error?error:bad!==-1?t('Prüfe Lang- und Kurznamen in Zeile ','Check both names in row ')+(bad+1)+'.':
      removed.length?t('Nur leere Instrumente lassen sich entfernen.','Only empty parts can be removed.'):
      t('Ein Klangwechsel lässt die Noten unverändert.','Changing the sound leaves the notes intact.')
  }
  function rowLabel(button,row){
    button.querySelector('strong').textContent=describe(row)
    button.querySelector('small').textContent=row.short
    button.classList.toggle('incomplete',!!invalid(row))
  }
  function render(focus=false){
    title.textContent=t('Partitur','Score')+' · '+rows.length
    up.disabled=selected===0
    down.disabled=selected===rows.length-1
    remove.disabled=rows.length===1
    list.replaceChildren(...rows.map((row,i)=>{
      const node=el('button','ensemblePart')
      node.type='button'
      node.dataset.index=i
      if(row.id)node.dataset.id=row.id
      else node.dataset.instrument=row.instrument
      node.setAttribute('role','option')
      node.setAttribute('aria-selected',String(i===selected))
      node.tabIndex=i===selected?0:-1
      node.classList.toggle('joined',joined(i))
      node.classList.toggle('continues',joined(i+1))
      node.append(el('span','ensembleNumber',i+1),el('strong'),el('small'))
      if(row.kind==='piano')node.append(el('span','ensembleTag',t('2 Zeilen','2 staves')))
      if(!row.id)node.append(el('span','ensembleTag',t('Neu','New')))
      rowLabel(node,row)
      node.onclick=()=>{selected=i;render(true)}
      return node
    }))
    const part=rows[selected]
    name.value=part.name
    short.value=part.short
    soundField.hidden=part.kind==='drum'
    fields.classList.toggle('unpitched',soundField.hidden)
    if(!soundField.hidden){
      const choices=new Map(sounds)
      const prior=part.id?originals.get(part.id).sound??'':undefined
      for(const value of [prior,part.sound]){
        if(value!=null&&!choices.has(value))choices.set(value,value||t('Standard','Default'))
      }
      sound.replaceChildren(...Array.from(choices,([value,label])=>new Option(label,value)))
      sound.value=part.sound
    }
    join.disabled=!selected
    join.checked=joined(selected)
    previous.textContent=selected?t('Klammer mit ','Bracket with ')+describe(rows[selected-1]):
      t('Mit vorigem Instrument verklammern','Bracket with previous instrument')
    previous.title=previous.textContent
    feedback()
    const active=list.children[selected]
    active.scrollIntoView({block:'nearest'})
    if(focus)active.focus({preventScroll:true})
  }
  name.oninput=short.oninput=()=>{
    const part=rows[selected]
    part.name=name.value
    part.short=short.value
    rowLabel(list.children[selected],part)
    feedback()
  }
  sound.onchange=()=>{
    rows[selected].sound=sound.value
    rowLabel(list.children[selected],rows[selected])
    feedback()
  }
  join.onchange=()=>{
    // Alter exactly one boundary, including after a move split a bracket.
    const links=rows.map((_,i)=>joined(i))
    links[selected]=join.checked
    rows.forEach((row,i)=>{row.group=links[i]?rows[i-1].group:Symbol()})
    render()
  }
  function move(delta,focus=false){
    if(!rows[selected+delta])return
    const [item]=rows.splice(selected,1)
    selected+=delta
    rows.splice(selected,0,item)
    render(focus)
  }
  up.onclick=()=>move(-1)
  down.onclick=()=>move(1)
  remove.onclick=()=>{
    const [row]=rows.splice(selected,1)
    if(row.id)removed.push({row,index:selected})
    selected=Math.min(selected,rows.length-1)
    render(true)
  }
  restore.onclick=()=>{
    const {row,index}=removed.pop()
    selected=Math.min(index,rows.length)
    rows.splice(selected,0,row)
    render(true)
  }
  list.onkeydown=e=>{
    const step={ArrowUp:-1,ArrowDown:1}[e.key]
    if(!step)return
    e.preventDefault()
    if(e.altKey)move(step,true)
    else if(rows[selected+step]){selected+=step;render(true)}
  }
  const {column,search}=library(catalog,item=>{
    const [part]=draft([{...item,name:localized(item)}])
    rows.push(part)
    selected=rows.length-1
    render()
  })
  const layout=el('div','ensembleLayout')
  layout.append(column,editor)
  layout.onkeydown=e=>{
    if(!e.isComposing&&(e.metaKey||e.ctrlKey)&&e.key==='Enter'){
      e.preventDefault()
      apply.click()
    }
  }
  modal(t('Besetzung','Instruments'),[layout,actions],'ensembleDialog')
  render(!!initial)
  if(!initial)search.focus()
}
