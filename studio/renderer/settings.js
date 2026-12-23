import {$,el,t,action,modal,dismiss,report,toast,icon} from './ui.js'

// Each list runs from seven flats to seven sharps. Keep key and mode in
// one control so switching between parallel and relative keys is unambiguous.
const keys={
  major:'cf gf df af ef bf f c g d a e b fs cs',
  minor:'af ef bf f c g d a e b fs cs gs ds as'
}
const german={cf:'Ces',gf:'Ges',df:'Des',af:'As',ef:'Es',bf:'B',b:'H',fs:'Fis',cs:'Cis',gs:'Gis',ds:'Dis',as:'Ais'}
export function keyName(note,mode){
  const de=german[note]||note.toUpperCase()
  const en=note[0].toUpperCase()+({f:'♭',s:'♯'}[note[1]]||'')
  return t(mode==='major'?de+'-Dur':de.toLowerCase()+'-Moll',en+' '+mode)
}
export function keyMenu({key,mode}){
  const menu=el('select')
  if(!key||!mode){menu.add(new Option('—',''));menu.disabled=true;return menu}
  for(const [kind,notes] of Object.entries(keys)){
    const group=el('optgroup'),major=kind==='major'
    group.label=major?t('Dur','Major'):t('Moll','Minor')
    notes.split(' ').forEach((note,i)=>{
      const name=keyName(note,kind)
      const signs=i===7?'':'  ·  '+Math.abs(i-7)+(i>7?'♯':'♭')
      group.append(new Option(name+signs,note+'/'+kind))
    })
    menu.append(group)
  }
  menu.value=key+'/'+mode
  return menu
}

export function meterMenu({meter,meterEditable}){
  const menu=el('select')
  const meters=['2/4','3/4','4/4','5/4','6/4','3/8','4/8','5/8','6/8','7/8','9/8','12/8','2/2','3/2']
  if(!meters.includes(meter))meters.unshift(meter)
  for(const value of meters)menu.add(new Option(value||'—',value||''))
  menu.value=meter||''
  menu.disabled=!meterEditable
  return menu
}

export function field(name,label,control,extra){
  const wrap=el('div','settingField'),caption=el('label','',label)
  caption.htmlFor=control.id='setting-'+name
  wrap.append(caption,control)
  if(extra)wrap.append(extra)
  return wrap
}

export function tapTempo(tempo,tap,refresh){
  const taps=[]
  let timer
  const reset=()=>{taps.length=0;tap.textContent='Tap'}
  tap.type='button'
  tap.title=t('Zum Bestimmen des Tempos mehrmals im Takt tippen','Tap in time to set the tempo')
  tap.setAttribute('aria-label',tap.title)
  tap.disabled=tempo.disabled
  tap.onclick=()=>{
    const now=performance.now()
    clearTimeout(timer)
    timer=setTimeout(reset,3000)
    taps.push(now)
    if(taps.length>6)taps.shift()
    if(taps.length===1){tap.textContent=t('Nochmal','Again');return}
    tap.textContent='Tap'
    tempo.value=Math.round(60000*(taps.length-1)/(now-taps[0]))
    refresh()
  }
  tempo.oninput=reset
  return ()=>clearTimeout(timer)
}

export async function openSettings({file,hash,focus}){
  const dialog=$('modal'),loading=el('p','',t('Lese Partitur …','Reading score…'))
  const close=dialog.querySelector('.panelTitle [data-cmd=dismiss]')
  let pending=false,stopTap
  const guard=e=>{if(pending){e.preventDefault();e.stopImmediatePropagation()}}
  modal(t('Partitur','Score settings'),[loading],'scoreSettings',()=>{
    stopTap?.()
    dialog.removeEventListener('cancel',guard,true)
    close.disabled=false
  })
  dialog.addEventListener('cancel',guard,true)
  let initial
  try{initial=await window.studio.scoreSettings({file,hash})}
  catch(e){if(loading.isConnected)report(e);return}
  if(!loading.isConnected)return

  const form=el('form','settingsForm'),fields=el('fieldset')
  const credits={}
  function credit(name,label,columns){
    const input=credits[name]=el('input')
    input.autocomplete='off'
    input.spellcheck=false
    input.disabled=initial[name]===null
    input.value=initial[name]??''
    input.placeholder=input.disabled?'—':name==='opus'?t('Op. 12 Nr. 3','Op. 12 No. 3'):'Optional'
    const box=field(name,label,input)
    if(columns)box.style.gridColumn=columns
    return box
  }
  const key=keyMenu(initial),meter=meterMenu(initial)
  const tempo=el('input')
  tempo.type='number'
  tempo.min=tempo.step='1'
  tempo.required=true
  tempo.disabled=initial.tempo===null
  tempo.value=initial.tempo??''
  tempo.placeholder='—'
  const tap=el('button','tapTempo','Tap')
  fields.append(
    credit('title',t('Titel','Title')),
    credit('subtitle',t('Untertitel','Subtitle'),'1/-2'),
    credit('opus','Opus','-2/-1'),
    credit('composer',t('Komponist','Composer'),'1/-2'),
    credit('poet',t('Textdichter','Lyricist'),'-2/-1'),
    field('key',t('Tonart','Key signature'),key),
    field('meter',t('Taktart','Time signature'),meter),
    field('tempo','Tempo · ♩/min',tempo,tap)
  )

  const hint=el('small','settingHint'),message=el('span')
  hint.append(icon('info'),message)
  const error=el('div','errorText')
  error.setAttribute('role','alert')
  const controls=el('div','settingControls')
  const cancel=action(t('Abbrechen','Cancel'),'dismiss')
  cancel.type='button'
  const save=el('button','primary',t('Prüfen & speichern','Check & save'))
  save.type='submit'
  controls.append(cancel,save)

  function changes(){
    const result={}
    for(const [name,input] of Object.entries({...credits,meter,tempo})){
      const value=input===tempo?input.valueAsNumber:input.value
      if(!input.disabled&&value!==initial[name])result[name]=value
    }
    if(!key.disabled){
      const [tonic,mode]=key.value.split('/')
      if(tonic!==initial.key)result.key=tonic
      if(mode!==initial.mode)result.mode=mode
    }
    return result
  }
  function refresh(){
    error.textContent=''
    const changed=changes()
    save.disabled=!Object.keys(changed).length
    const tips=[]
    if(changed.key||changed.mode)tips.push(t('Die Vorzeichnung ändert sich. Die Tonhöhen bleiben erhalten.',
      'The key signature changes. Existing pitches stay the same.'))
    if([...Object.values(credits),key,tempo].some(field=>field.disabled)||!initial.meter)
      tips.push(t('Ausgegraute Angaben kannst du direkt in score.ly bearbeiten.','Edit unavailable settings directly in score.ly.'))
    else if(meter.disabled)tips.push(t('Hier kannst du die Taktart nur bei leeren Takten ändern. Für Taktwechsel wähle eine Note und öffne Wechsel.',
      'Changing the meter here requires empty measures. For time signature changes, select a note and open Changes.'))
    else if(changed.meter)tips.push(t('Alle Taktpausen werden angepasst.','All measure rests will be adjusted.'))
    message.textContent=tips.join(' ')
    hint.hidden=!tips.length
  }
  stopTap=tapTempo(tempo,tap,refresh)
  form.oninput=refresh
  form.onkeydown=e=>{
    if((e.metaKey||e.ctrlKey)&&e.key==='Enter'){e.preventDefault();form.requestSubmit()}
  }
  form.onsubmit=async e=>{
    e.preventDefault()
    if(pending||save.disabled)return
    const change={action:'settings',...changes()}
    pending=fields.disabled=save.disabled=cancel.disabled=close.disabled=true
    error.textContent=''
    const label=save.textContent
    save.textContent=t('Prüfe …','Checking…')
    try{
      await window.studio.edit({file,hash,change})
      if(form.isConnected){dismiss();toast(t('Partitur gespeichert','Score saved'))}
    }catch(e){
      if(!form.isConnected)return
      pending=fields.disabled=save.disabled=cancel.disabled=close.disabled=false
      save.textContent=label
      error.textContent=e.message
    }
  }
  form.append(fields,hint,error,controls)
  loading.replaceWith(form)
  refresh()
  if(Object.hasOwn(credits,focus)){
    const input=credits[focus]
    if(input.disabled)cancel.focus()
    else {input.focus();input.select()}
  }else form.querySelector('input:enabled,select:enabled,button:enabled')?.focus()
}
