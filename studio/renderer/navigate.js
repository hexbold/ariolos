import {dismiss,el,icon,modal,t} from './ui.js'

const fold=text=>text.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replaceAll('ß','ss')
const barName=bar=>t('Takt ','Bar ')+bar+(bar==='0'?t(' · Auftakt',' · Pickup'):'')

export function navigate({labels,markers=[],bar,jump,recent=[]}){
  const bars=new Set(labels)
  const signs=markers.filter(m=>bars.has(m.bar)).map(m=>({...m,key:fold(String(m.value))}))
  const edits=recent.filter(m=>bars.has(m.bar)).map(m=>({...m,key:fold(m.label+' '+m.name)}))
  const tabs=el('div','changeTabs navigateTabs')
  const normal=el('button','',t('Takte und Zeichen','Bars and marks'))
  const edited=el('button','',t('Zuletzt bearbeitet','Recent edits'))
  edited.id='navigateRecent'
  tabs.append(normal,edited)
  tabs.hidden=!edits.length
  let history=false
  const field=el('div','settingField'),input=el('input')
  input.id='navigateQuery'
  const placeholder=signs.length?t('Taktnummer oder Probenzeichen','Bar number or rehearsal mark'):t('Taktnummer','Bar number')
  input.autocomplete='off'
  input.spellcheck=false
  input.setAttribute('role','combobox')
  input.setAttribute('aria-autocomplete','list')
  field.append(input)

  const info=el('small','navigateInfo')
  const range=labels.length>1?t('Takte ','Bars ')+labels[0]+'–'+labels.at(-1):barName(labels[0])
  info.id='navigateInfo'
  info.append(el('span','',range))
  if(bars.has(bar))info.append(el('span','',t('Aktueller Takt ','Current bar ')+bar))
  input.setAttribute('aria-describedby',info.id)
  const list=el('div'),rows=el('div','navigateRows'),status=el('small')
  list.id='navigateResults'
  list.setAttribute('role','listbox')
  list.setAttribute('aria-label',t('Sprungziele','Destinations'))
  list.append(rows)
  input.setAttribute('aria-controls',list.id)
  status.id='navigateStatus'
  status.setAttribute('role','status')

  const controls=el('div','settingControls'),go=el('button','primary trailing',t('Springen','Go'))
  const cancel=el('button','',t('Abbrechen','Cancel'))
  cancel.id='navigateCancel'
  cancel.onclick=dismiss
  go.id='navigateGo'
  go.append(icon('arrow'))
  const hint=el('small','navigateHint')
  hint.append(el('kbd','','↑'),el('kbd','','↓'),t('Auswählen','Select'))
  controls.append(hint,cancel,go)
  let matches=[],active=-1
  function choose(index){
    const target=matches[index]
    if(!target)return
    dismiss()
    if(target.open)target.open()
    else jump(target.bar)
  }
  go.onclick=()=>choose(active)

  // Only render a small window of rehearsal marks. Typed bar numbers
  // contribute a single row even in scores with thousands of bars.
  const height=40
  rows.style.setProperty('--navigateRow',height+'px')
  let visibleStart
  function draw(){
    const first=Math.max(0,Math.floor(list.scrollTop/height)-4)
    if(first===visibleStart)return
    visibleStart=first
    const last=Math.min(matches.length,first+16)
    const nodes=[]
    for(let i=first;i<last;i++){
      const {bar,value}=matches[i],row=el('div','navigateOption')
      row.id='navigateOption'+i
      row.dataset.bar=bar
      row.style.top=i*height+'px'
      row.setAttribute('role','option')
      row.setAttribute('aria-posinset',i+1)
      row.setAttribute('aria-setsize',matches.length)
      row.setAttribute('aria-selected',i===active)
      if(matches[i].open){
        const {id,label,name}=matches[i]
        row.dataset.navigateEdit=id
        row.title=label+' · '+name
        row.setAttribute('aria-label',row.title)
        row.append(el('span','editLocation',label),el('strong','editName',name))
      }else if(value===undefined){
        row.dataset.navigateBar=bar
        row.append(icon('score'),el('strong','',barName(bar)))
      }else{
        row.dataset.navigateMarker=value
        row.title=value+' · '+barName(bar)
        const label=el('strong','navigateSign',value)
        label.dir='auto'
        row.append(label,el('small','',barName(bar)))
      }
      row.onmousedown=e=>e.preventDefault()
      row.onclick=()=>choose(i)
      nodes.push(row)
    }
    rows.replaceChildren(...nodes)
    if(active>=first&&active<last)input.setAttribute('aria-activedescendant','navigateOption'+active)
    else input.removeAttribute('aria-activedescendant')
  }
  list.onscroll=draw
  function select(index){
    active=index
    visibleStart=undefined
    go.disabled=active<0
    if(active>=0){
      const top=active*height
      if(top<list.scrollTop)list.scrollTop=top
      else if(top+height>list.scrollTop+list.clientHeight)list.scrollTop=top+height-list.clientHeight
    }
    draw()
  }
  function search(){
    const text=input.value.trim(),key=fold(text),numeric=/^\d+$/.test(text)
    const direct=bars.has(text)?text:numeric?text.replace(/^0+(?=\d)/,''):null
    const valid=bars.has(direct)
    if(history){
      matches=edits.filter(m=>numeric?m.bar===direct:m.key.includes(key))
    }else if(key){
      const hits=signs.filter(m=>m.key.includes(key))
      matches=hits.filter(m=>m.key===key).concat(hits.filter(m=>m.key!==key))
    }else matches=valid?[]:signs
    if(valid&&!history)matches.unshift({bar:direct})
    // A numeric mark never silently substitutes for a missing bar.
    const missing=numeric&&!valid
    status.textContent=history&&!matches.length?t('Keine passende Bearbeitung.','No matching edit.')
      :missing?t('Diesen Takt gibt es nicht.','No such bar.')
      :text&&!matches.length?signs.length?t('Kein passendes Probenzeichen.','No matching rehearsal mark.')
        :t('Gib eine Taktnummer ein.','Enter a bar number.'):''
    status.hidden=!status.textContent
    hint.hidden=!matches.length||(matches.length===1&&!!text&&!missing)
    list.hidden=!matches.length
    input.setAttribute('aria-expanded',!list.hidden)
    rows.style.height=matches.length*height+'px'
    list.scrollTop=0
    select((history||text)&&!missing&&matches.length?0:-1)
  }
  input.oninput=search
  input.onkeydown=e=>{
    if(e.isComposing)return
    if(!['ArrowDown','ArrowUp','Enter','Escape'].includes(e.key))return
    e.preventDefault()
    e.stopPropagation()
    if(e.key==='Escape')dismiss()
    else if(e.key==='Enter')choose(active)
    else if(matches.length){
      const down=e.key==='ArrowDown'
      select(active<0?(down?0:matches.length-1):(active+(down?1:-1)+matches.length)%matches.length)
    }
  }
  function switchTo(showEdits){
    history=showEdits
    normal.setAttribute('aria-pressed',String(!history))
    edited.setAttribute('aria-pressed',String(history))
    input.value=''
    input.placeholder=history?t('Takt, Instrument oder Ton','Bar, instrument or note'):placeholder
    input.setAttribute('aria-label',input.placeholder)
    search()
    input.focus()
  }
  normal.onclick=()=>switchTo(false)
  edited.onclick=()=>switchTo(true)
  modal(t('Gehe zu','Go to'),[tabs,field,info,status,list,controls],'navigateDialog')
  switchTo(false)
}
