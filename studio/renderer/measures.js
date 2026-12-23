import {action,dismiss,el,modal,t} from './ui.js'

export function barActions(event,count,pickupInfo,apply,openForm,rangeAction){
  const {bar}=event
  const pickup=bar==='0'
  const title=pickup?t('Auftakt','Pickup'):t('Takt ','Bar ')+bar
  const submit=id=>{dismiss();apply(id)}
  const insert=action(pickup?t('Leeren Takt nach dem Auftakt einfügen','Insert an empty bar after the pickup')
    :t('Leeren Takt nach Takt '+bar+' einfügen','Insert an empty bar after bar '+bar),'insertBar','plus','choice')
  const duplicate=action(t('Takt duplizieren','Duplicate bar'),'duplicateBar','copy','choice')
  const remove=action(t('Takt entfernen …','Remove bar…'),'askRemoveBar','minus','choice danger')
  insert.onclick=()=>submit('insertBar')
  duplicate.onclick=()=>submit('duplicateBar')
  remove.onclick=()=>{
    const cancel=action(t('Abbrechen','Cancel'),'dismiss')
    const confirm=action(t('Takt entfernen','Remove bar'),'removeBar',null,'danger outline')
    confirm.onclick=()=>submit('removeBar')
    const buttons=el('div','sourceControls')
    buttons.append(el('div','flex'),cancel,confirm)
    modal(t(title+' entfernen?','Remove bar '+bar+'?'),[
      el('p','',t('Damit entfernst du den gesamten Takt aus allen Notensystemen. Du kannst diesen Schritt rückgängig machen.',
        'This removes the entire bar from all staves. You can undo this change.')),
      buttons
    ])
    cancel.focus()
  }
  duplicate.disabled=pickup
  remove.disabled=pickup||count<=1
  const nodes=[]
  const group=el('div','measureChoices')
  const range=action(t('Taktbereich auswählen …','Select measures…'),'chooseBars','ensemble','choice')
  range.onclick=()=>{dismiss();rangeAction('chooseBars')}
  const many=action(t('Takte einfügen …','Insert measures…'),'insertBars','plus','choice')
  many.onclick=()=>{dismiss();rangeAction('insertBars')}
  group.append(range,many)
  nodes.push(group,el('small','',t('Taktgrenzen gelten für alle Notenzeilen.','Measure boundaries apply to all staves.')))
  if(!pickup&&event.onset>0){
    const split=action(t('Vor dieser Note oder Pause teilen …','Split before this note or rest…'),'splitBar','cut','choice')
    split.onclick=()=>{dismiss();rangeAction('splitBar')}
    nodes.push(split)
  }
  function form(key,label){
    if(!(key==='pickup'?pickupInfo:event[key]))return
    const b=action(label,'showForm',key,'choice')
    b.dataset.form=key
    b.onclick=()=>openForm(key)
    nodes.push(b)
  }
  form('barline',t('Taktstrich ändern …','Change barline…'))
  form('repeat',event.repeat?.count?t('Wiederholung ändern …','Edit repeat…'):t('Wiederholung einfügen …','Add repeat…'))
  form('pickup',pickupInfo?.duration?t('Auftakt ändern …','Edit pickup…'):t('Auftakt einfügen …','Add pickup…'))
  if(event.repeat?.count)insert.disabled=duplicate.disabled=remove.disabled=true
  nodes.push(insert,duplicate,remove)
  if(event.repeat?.count)nodes.push(el('small','',t('Löse die Wiederholung auf, um Takte einzufügen oder zu entfernen.',
    'Remove the repeat to insert or delete measures.')))
  if(pickup&&!pickupInfo)nodes.push(el('small','',t('Den Auftakt kannst du im Quelltext ändern.','Edit the pickup in the source view.')))
  else if(count<=1)nodes.push(el('small','',t('Ein vollständiger Takt muss bleiben.','Keep at least one full bar.')))
  modal(title,nodes)
  nodes.find(node=>node.tagName==='BUTTON'&&!node.disabled)?.focus()
}

// An anacrusis ends on the downbeat. Availability comes from the same
// operation that protects attacks on every staff when shortening it.
export function pickupDialog(info,apply,noteIcon){
  const {duration,meter,values,removable}=info
  const form=el('form','settingsForm')
  const grid=el('div','pickupGrid')
  const caption=el('output','pickupLength')
  caption.setAttribute('aria-live','polite')
  const controls=el('div','settingControls')
  const cancel=el('button','',t('Abbrechen','Cancel'))
  cancel.type='button'
  cancel.onclick=dismiss
  const save=el('button','primary',duration?t('Übernehmen','Apply'):t('Auftakt einfügen','Add pickup'))
  save.id='pickupApply'
  const finish=value=>{dismiss();apply({action:'pickup',value})}
  if(removable){
    const remove=el('button','danger',t('Auftakt entfernen','Remove pickup'))
    remove.id='removePickup'
    remove.type='button'
    remove.onclick=()=>finish('')
    controls.append(remove)
  }
  controls.append(cancel,save)
  let current=duration||(values.includes('8')?'8':values[0])
  const bases=[1,2,4,8,16,32,64,128].filter(base=>values.some(v=>parseInt(v,10)===base))
  const names=t(['Ganze','Halbe','Viertel','Achtel','16tel','32stel','64stel','128stel'],
    ['Whole','Half','Quarter','Eighth','16th','32nd','64th','128th'])
  const fraction=value=>{
    const [base,...dots]=value.split('.')
    return [1,3,7][dots.length]+'/'+(Number(base)*2**dots.length)
  }
  function select(value){
    current=value
    save.disabled=!value||value===duration
    for(const b of grid.querySelectorAll('button'))b.setAttribute('aria-pressed',String(b.dataset.pickup===current))
    caption.textContent=t('Auftakt ','Pickup ')+(duration&&duration!==value?fraction(duration)+' → ':'')+
      fraction(current)+t('   ·   Takt 1  ','   ·   Bar 1  ')+meter
  }
  grid.style.setProperty('--bases',bases.length)
  for(const base of bases)grid.append(el('span','','1/'+base))
  for(const n of [0,1,2])for(const base of bases){
    const value=base+'.'.repeat(n)
    const b=el('button')
    b.type='button'
    b.dataset.pickup=value
    b.title=names[Math.log2(base)]+t(['',', punktiert',', doppelt punktiert'],['',', dotted',', double dotted'])[n]
    b.setAttribute('aria-label',b.title)
    b.disabled=!values.includes(value)
    b.append(noteIcon(base),el('span','','·'.repeat(n)))
    b.onclick=()=>select(value)
    grid.append(b)
  }
  const hint=duration?t('Die Noten behalten ihren Abstand zu Takt 1. Kürzen kannst du nur um freie Pausen am Anfang.',
    'Notes keep their distance from bar 1. Only empty time at the beginning can be trimmed.'):
    t('Der Auftakt beginnt als Pause in allen Systemen. Die bisherigen Taktnummern bleiben erhalten.',
      'The pickup starts as a rest on all staves. Existing bar numbers stay the same.')
  form.append(caption,grid,el('small','',hint),controls)
  form.onsubmit=e=>{e.preventDefault();if(!save.disabled)finish(current)}
  select(current)
  modal(duration?t('Auftakt ändern','Edit pickup'):t('Auftakt vor Takt 1','Pickup before bar 1'),[form],'scoreSettings formDialog')
  grid.querySelector('[aria-pressed=true]')?.focus()
}
