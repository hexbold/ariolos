import {dismiss,el,modal,t,icon} from './ui.js'

function controls(apply,remove){
  const row=el('div','settingControls')
  const cancel=el('button','',t('Abbrechen','Cancel')),save=el('button','primary',t('Übernehmen','Apply'))
  save.type='submit'
  save.id='formApply'
  const finish=change=>{dismiss();apply(change)}
  if(remove){
    const button=el('button','danger',t('Wiederholung entfernen','Remove repeat'))
    button.id='removeRepeat'
    button.type='button'
    button.onclick=()=>finish({action:'repeat',remove:true})
    row.append(button)
  }
  cancel.type='button'
  cancel.onclick=dismiss
  row.append(cancel,save)
  return {row,save,finish}
}

export function barlineDialog(event,apply,repeat){
  const {row,save,finish}=controls(apply)
  const form=el('form','settingsForm')
  const choice=el('div','barlineChoices')
  let selected
  function select(b){
    selected=b
    for(const option of choice.children)option.setAttribute('aria-pressed',String(b===option))
    save.disabled=b.dataset.barline===event.barline.value
  }
  for(const [code,label] of [['',t('Einfach','Single')],['||',t('Doppelt','Double')],['|.',t('Schluss','Final')]]){
    const b=el('button')
    b.type='button'
    b.dataset.barline=code
    const symbol=el('span','barlineSymbol')
    symbol.setAttribute('aria-hidden','true')
    b.append(symbol,label)
    b.onclick=()=>select(b)
    choice.append(b)
    if(event.barline.value===code)selected=b
  }
  select(selected)
  form.append(choice)
  if(event.repeat){
    const button=el('button','formRepeatLink')
    button.type='button'
    button.dataset.form='repeat'
    button.append(icon('repeat'),event.repeat.count?t('Wiederholung ändern …','Edit repeat…'):
      t('Wiederholung mit diesem Takt …','Repeat this measure…'))
    button.onclick=repeat
    form.append(button)
  }
  form.onsubmit=e=>{
    e.preventDefault()
    if(!save.disabled)finish({action:'barline',value:selected.dataset.barline})
  }
  form.append(row)
  modal(t('Taktstrich nach Takt ','Barline after bar ')+event.bar,[form],'scoreSettings formDialog')
  selected.focus()
}

function number(id,label,n,min,max){
  const input=el('input')
  input.type='number'
  input.required=true
  input.id=id
  input.min=min
  input.max=max
  input.value=n
  const wrap=el('label','settingField')
  wrap.append(el('span','',label),input)
  return {input,wrap}
}

// The endings are inclusive ranges. Dividing the common section and both
// endings by their starting bars prevents silent gaps and overlapping bars.
export function repeatDialog(event,labels,last,apply){
  const original=event.repeat
  const editing=original.count!=null
  const {row,save,finish}=controls(apply,editing)
  const form=el('form','settingsForm')
  const fields=el('div','repeatFields'),alternatives=el('div','endingFields')
  const lo=Number(labels[0]),hi=Number(labels.at(-1))
  const a=Number(original.start??event.bar),b=Number(original.end??last??event.bar)
  const start=number('repeatStart',t('Von Takt','First bar'),a,lo,hi)
  const end=number('repeatEnd',t('Bis Takt','Last bar'),b,lo,hi)
  const count=number('repeatCount',t('Durchgänge','Passes'),original.count??2,2,999)
  fields.append(start.wrap,end.wrap,count.wrap)
  const option=el('label','endingOption'),toggle=el('input')
  toggle.id='repeatEndings'
  toggle.type='checkbox'
  toggle.checked=!!original.endings?.length
  option.append(toggle,t('Unterschiedliche Endungen','Alternate endings'))
  const endings=[]
  const pinned=new Set()
  function addEnding(n,pin=false){
    const i=endings.length
    const id=['endingOne','endingTwo'][i]||'ending'+(i+1)
    const field=number(id,t((i+1)+'. Klammer ab Takt','Ending '+(i+1)+' from bar'),n??'',lo,hi)
    alternatives.append(field.wrap)
    endings.push(field.input)
    if(pin)pinned.add(field.input)
    field.input.oninput=()=>pinned.add(field.input)
  }
  for(const n of original.endings||[null,null])addEnding(n,n!==null)
  const options=el('div','endingControls')
  const more=el('button','',t('Klammer hinzufügen','Add ending'))
  const fewer=el('button','',t('Letzte Klammer entfernen','Remove last ending'))
  more.prepend(icon('plus'))
  fewer.prepend(icon('minus'))
  more.id='addEnding'
  fewer.id='removeEnding'
  more.type=fewer.type='button'
  options.append(more,fewer)
  const info=el('div','playOrder')
  const title=el('strong','',t('Abspielreihenfolge','Playback order'))
  const order=el('output')
  order.id='repeatOrder'
  order.setAttribute('aria-live','polite')
  info.append(title,order)
  let request
  const range=(from,to)=>from===to?String(from):from+'–'+to
  const valid=input=>input.validity.valid&&Number.isInteger(input.valueAsNumber)
  function refresh(){
    const x=start.input.valueAsNumber,y=end.input.valueAsNumber,times=count.input.valueAsNumber
    const on=toggle.checked
    alternatives.hidden=options.hidden=!on
    fewer.hidden=endings.length<=2
    more.disabled=!valid(start.input)||hi-x<=endings.length||endings.length>=999
    // Keep suggestions aligned to the right edge even while replacing a
    // number. A field the musician has edited owns its position thereafter.
    for(const [i,input] of endings.entries()){
      input.disabled=!on
      if(on&&!pinned.has(input))input.value=valid(end.input)&&y-x>=endings.length?y-endings.length+1+i:''
    }
    const cuts=on?endings.map(input=>input.valueAsNumber):[]
    let error
    if(!valid(start.input)||!valid(end.input)||x>y)
      error=t('Wähle Takte zwischen '+lo+' und '+hi+'.','Choose bars between '+lo+' and '+hi+'.')
    else if(!valid(count.input)||times<cuts.length)
      error=t('Wähle '+Math.max(2,cuts.length)+' bis 999 Durchgänge.','Choose '+Math.max(2,cuts.length)+' to 999 passes.')
    else if(on&&(y-x<cuts.length||cuts.some((cut,i)=>!valid(endings[i])||cut<=(cuts[i-1]??x)||cut>y)))
      error=t('Vor der ersten Klammer muss mindestens ein gemeinsamer Takt liegen. Jede Klammer braucht einen eigenen Takt.',
        'Include at least one common measure before the first ending and a separate bar for each ending.')
    request={action:'repeat',start:String(x),end:String(y),count:times,endings:cuts.map(String)}
    save.disabled=!!error||(editing&&request.start===original.start&&request.end===original.end&&
      times===original.count&&String(request.endings)===String(original.endings||[]))
    info.classList.toggle('invalidOrder',!!error)
    title.hidden=!!error
    if(error){order.textContent=error;return}
    const prefix=(text,n)=>n===1?text:n+' × ('+text+')'
    const sections=[]
    if(on)for(const [i,cut] of cuts.entries()){
      const pass=i===0?times-cuts.length+1:1
      const part=range(x,cuts[0]-1)+' → '+range(cut,(cuts[i+1]??y+1)-1)
      sections.push(prefix(part,pass))
    }
    else sections.push(prefix(range(x,y),times))
    order.textContent=sections.join('   ·   ')
  }
  function makeRoom(){
    const first=start.input.valueAsNumber+endings.length
    if(valid(start.input)&&valid(end.input)&&end.input.valueAsNumber<first&&hi>=first)end.input.value=first
    if(valid(count.input)&&count.input.valueAsNumber<endings.length)count.input.value=endings.length
  }
  toggle.onchange=()=>{
    if(toggle.checked)makeRoom()
    refresh()
  }
  more.onclick=()=>{
    const prev=endings.at(-1)
    if(pinned.has(prev)&&prev.valueAsNumber===end.input.valueAsNumber&&prev.valueAsNumber<hi)
      end.input.value=prev.valueAsNumber+1
    addEnding()
    makeRoom()
    refresh()
    endings.at(-1).focus()
  }
  fewer.onclick=()=>{
    pinned.delete(endings.pop())
    alternatives.lastElementChild.remove()
    refresh()
  }
  form.oninput=refresh
  form.onsubmit=e=>{e.preventDefault();if(!save.disabled)finish(request)}
  form.append(fields,option,alternatives,options,info,row)
  refresh()
  modal(t('Wiederholung','Repeat'),[form],'scoreSettings formDialog')
  end.input.focus()
  end.input.select()
}
