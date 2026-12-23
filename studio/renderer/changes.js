import {el,t,modal,dismiss} from './ui.js'
import {keyMenu,meterMenu,field,tapTempo} from './settings.js'
import {positionContext} from './selection-context.js'

const clefs=[
  ['treble','Violinschlüssel','Treble'],['bass','Bassschlüssel','Bass'],
  ['alto','Altschlüssel','Alto'],['tenor','Tenorschlüssel','Tenor'],
  ['soprano','Sopranschlüssel','Soprano'],['mezzosoprano','Mezzosopranschlüssel','Mezzo-soprano'],
  ['baritone','Baritonschlüssel (C)','Baritone (C)'],['varbaritone','Baritonschlüssel (F)','Baritone (F)'],
  ['subbass','Subbassschlüssel','Sub-bass'],['french','Französischer Violinschlüssel','French violin'],
  ['treble_8','Violinschlüssel · Oktave tiefer','Treble · octave below'],['treble^8','Violinschlüssel · Oktave höher','Treble · octave above'],
  ['bass_8','Bassschlüssel · Oktave tiefer','Bass · octave below'],['bass^8','Bassschlüssel · Oktave höher','Bass · octave above'],
  ['percussion','Schlagzeugschlüssel','Percussion']
]
export const changeName=role=>({
  clef:t('Schlüssel','Clef'),keyChange:t('Tonart','Key signature'),meterChange:t('Taktart','Time signature'),
  tempo:'Tempo',rehearsal:t('Probenzeichen','Rehearsal mark'),
  repeat:t('Wiederholung','Repeat'),barline:t('Taktstrich','Barline')
})[role]
export const removal=(role,atBeat=false)=>['clef','rehearsal','barline'].includes(role)?{action:role,value:''}:
  {action:role,remove:true,...(role==='tempo'&&atBeat?{atBeat:true}:{})}
export function signatureValue(mark){
  const event=mark.event
  if(mark.role==='rehearsal')return mark.value
  if(mark.role==='repeat'){
    const {start,end,count}=event.repeat
    return (start===end?start:start+'–'+end)+' · '+count+'×'
  }
  if(mark.role==='barline')return ({'':t('Einfach','Single'),'||':t('Doppelt','Double'),'|.':t('Schluss','Final')})[event.barline.value]
  if(mark.role==='clef'){
    const [,de,en]=clefs.find(([name])=>name===event.clefChange.value)||[]
    return t(de,en)
  }
  if(mark.role==='keyChange')return keyMenu(event.keyChange).selectedOptions[0]?.text
  if(mark.role==='meterChange')return [event.meter.meter,event.meter.groups?.join('+')].filter(Boolean).join(' · ')
  const tempo=mark.atBeat?event.beatTempo:event.tempo
  return (tempo.label?tempo.label+' · ':'')+unitName(tempo.unit)+' = '+tempo.bpm
}

export function keyAt(event){
  const {tonic,mode}=event.key||{}
  if(!tonic||!['major','minor'].includes(mode))return
  return {key:tonic.step+({1:'s','-1':'f'}[tonic.alter]||''),mode}
}
const unitName=value=>{
  const [base,...dots]=value.split('.')
  const de=['Ganze','Halbe','Viertel','Achtel','16tel','32stel','64stel','128stel']
  const en=['Whole','Half','Quarter','Eighth','16th','32nd','64th','128th']
  const index=Math.log2(+base)
  return t(de[index],en[index])+(dots.length?' '+('·'.repeat(dots.length)):'')
}

export function meterScope(ordered,event){
  let end=event.bar,occupied=false,previous
  const repeated=ordered.some(next=>next.repeat?.start!=null)
  for(const next of ordered){
    if(next.box.k<event.box.k){previous=next.meter?.meter;continue}
    if(next.box.k>event.box.k&&next.meter?.explicit)break
    end=next.bar
    if(next.bar!=='0'&&(next.pitches.length||next.drums?.length))occupied=true
  }
  const length=m=>{const [n,d]=m.split('/');return n/d}
  const needsRebar=change=>{
    const meter=change.remove?previous:change.meter
    return change.action==='meterChange'&&occupied&&meter&&length(meter)!==length(event.meter.meter)
  }
  return {end,preview:change=>!repeated&&needsRebar(change),blocked:change=>repeated&&needsRebar(change)}
}
export const rebarLimit=()=>t(
  'In einer Partitur mit Wiederholungen kannst du die Länge beschriebener Takte noch nicht ändern. Wähle eine gleich lange Taktart oder begrenze den Wechsel auf leere Takte.',
  'In scores with repeats, measures with music must keep their length. Choose a meter of equal length or limit the change to empty measures.')

function grouping(info,preferred,refresh){
  const input=el('input'),options=el('div','groupChoices'),warning=el('small','errorText')
  const node=field('meterGroups',t('Balkengruppen','Beam groups'),input,options)
  input.placeholder=t('Automatisch','Automatic')
  input.autocomplete='off'
  input.maxLength=1023
  input.setAttribute('aria-describedby',warning.id='meterGroupWarning')
  warning.setAttribute('aria-live','polite')
  node.append(warning)
  const patterns={
    2:['1+1'],3:['2+1','1+2'],4:['2+2','1+1+1+1'],5:['2+3','3+2'],
    6:['3+3','2+2+2'],7:['2+2+3','2+3+2','3+2+2'],8:['3+3+2','3+2+3','2+3+3'],
    9:['3+3+3','2+2+2+3'],10:['3+3+2+2','2+3+2+3'],11:['3+3+3+2','3+2+3+3'],12:['3+3+3+3','4+4+4']
  }
  const drafts=new Map()
  if(info?.groups)drafts.set(parseInt(info.meter),info.groups.join('+'))
  if(preferred?.meter)drafts.set(parseInt(preferred.meter),preferred.groups?.join('+')||'')
  let beats
  function read(){
    const text=input.value.trim()
    if(!text)return []
    if(!/^[1-9]\d{0,2}(?:\s*\+\s*[1-9]\d{0,2})+$/.test(text))return null
    const groups=text.split('+').map(Number)
    return groups.reduce((s,n)=>s+n,0)===beats?groups:null
  }
  function update(n){
    if(beats!==n){
      drafts.set(beats,input.value)
      beats=n
      node.hidden=!(n>1&&n<=256)
      input.value=drafts.get(n)||''
      options.replaceChildren()
      for(const value of ['',...patterns[n]||[]]){
        const button=el('button','',value||input.placeholder)
        button.type='button'
        button.dataset.groups=value
        button.onclick=()=>{input.value=value;refresh()}
        options.append(button)
      }
    }
    const groups=read()
    for(const button of options.children)
      button.setAttribute('aria-pressed',String(groups?.join('+')===button.dataset.groups))
    input.setAttribute('aria-invalid',String(!groups))
    warning.textContent=groups?'':t('Die Gruppen müssen zusammen '+beats+' ergeben. Trenne sie mit +.',
      'Use + to separate groups that add up to '+beats+'.')
  }
  return {node,read,update}
}

export function changeDialog(event,initial,apply,scope,preferred){
  const tabs=el('div','changeTabs'),panels=el('div','changePanels'),form=el('form','settingsForm')
  const cancel=el('button','',t('Abbrechen','Cancel')),save=el('button','primary',t('Übernehmen','Apply'))
  const remove=el('button','danger',t('Entfernen','Remove'))
  cancel.type=remove.type='button'
  cancel.onclick=dismiss
  save.type='submit'
  const controls=el('div','settingControls')
  controls.append(remove,cancel,save)
  const choices=new Map()
  let role
  const confirm=change=>{dismiss();apply(change)}
  function refresh(){
    updateMeter()
    const choice=choices.get(role)
    save.disabled=!choice||!choice.changed()||(role==='meterChange'&&scope.blocked(time()))
    remove.hidden=role==='tempo'?!tempoHere()?.explicit||!!tempoHere()?.readOnly:!choice?.removable
    remove.disabled=role==='meterChange'&&choice.removable&&scope.blocked(removal(role))
    remove.title=remove.disabled?rebarLimit():''
  }
  function show(name){
    role=name
    for(const [id,{button,panel}] of choices){
      button.setAttribute('aria-pressed',String(name===id))
      panel.hidden=name!==id
      panel.disabled=panel.hidden
    }
    refresh()
    const field=choices.get(name).focus
    if(field.type==='number')field.select()
    else field.focus()
  }
  function add(name,nodes,hint,focus,enabled,changed,read,removable){
    const button=el('button','',changeName(name))
    button.dataset.change=name
    button.type='button'
    button.onclick=()=>show(name)
    tabs.append(button)
    const panel=el('fieldset','changePanel')
    panel.hidden=panel.disabled=true
    for(const node of nodes)node.hidden=!enabled
    const info=el('small','settingHint',enabled?hint:t('Bearbeite diese Stelle in score.ly.','Edit this passage in score.ly.'))
    panel.append(...nodes,info)
    panels.append(panel)
    choices.set(name,{button,panel,focus:enabled?focus:button,changed:()=>enabled&&changed(),read,removable:enabled&&removable})
  }
  const key=keyMenu(event.keyChange||keyAt(event)||{})
  const clef=el('select')
  for(const [value,de,en] of clefs)clef.add(new Option(t(de,en),value))
  clef.value=event.clefChange?.value||event.clef||''
  const original=clef.value
  const when=event.index===0?t('Ab Takt ','From bar ')+event.bar:t('Vor der Auswahl in Takt ','Before the selection in bar ')+event.bar
  const clefHint=when+t(' · Nur dieses System. Die Tonhöhen bleiben erhalten.',' · This staff only. Pitches stay the same.')
  add('clef',[field('localClef',t('Notenschlüssel','Staff clef'),clef)],clefHint,clef,
    event.canSetClef&&!!original&&!event.voiceCount&&!event.tuplet?.index,()=>clef.value!==original,
    ()=>({action:'clef',value:clef.value}),event.clefChange?.removable)
  const tonic=key.value
  add('keyChange',[field('localKey',t('Vorzeichnung','Key signature'),key)],
    t('Ab Takt '+event.bar+' für alle tonalen Systeme. Die notierten Töne bleiben erhalten.',
      'From bar '+event.bar+' on all pitched staves. Written pitches stay the same.'),key,
    event.canSetKey&&!!tonic,()=>key.value!==tonic,
    ()=>{const [tonic,mode]=key.value.split('/');return {action:'keyChange',key:tonic,mode}},event.keyChange&&event.box.k!==0)
  const meter=meterMenu({meter:event.meter?.meter,meterEditable:!!event.meter})
  meter.add(new Option(t('Eigene Taktart …','Custom time signature…'),'custom'))
  const numerator=el('input'),denominator=el('select')
  numerator.type='number'
  numerator.min='1'
  numerator.max='256'
  numerator.required=true
  for(const n of [1,2,4,8,16,32,64,128])denominator.add(new Option(String(n),String(n)))
  if(preferred?.meter){
    meter.value=preferred.meter
    if(!meter.value){
      meter.value='custom'
      ;[numerator.value,denominator.value]=preferred.meter.split('/')
    }
  }
  const top=field('meterBeats',t('Zähler','Numerator'),numerator)
  const bottom=field('meterUnit',t('Nenner','Denominator'),denominator)
  const ratio=()=>meter.value==='custom'?String(numerator.valueAsNumber)+'/'+denominator.value:meter.value
  const groups=grouping(event.meter,preferred,refresh)
  const time=()=>({action:'meterChange',meter:ratio(),groups:groups.read()})
  add('meterChange',[field('localMeter',t('Taktart','Time signature'),meter),top,bottom,groups.node],'',meter,
    !!event.meter,()=>numerator.validity.valid&&groups.read()&&(!event.meter.explicit||ratio()!==event.meter.meter||
      String(groups.read())!==String(event.meter.groups||[])),time,
    event.meter?.explicit&&event.box.k!==0)
  function updateMeter(){
    if(!event.meter)return
    const custom=meter.value==='custom'
    top.hidden=bottom.hidden=numerator.disabled=denominator.disabled=!custom
    if(!custom)[numerator.value,denominator.value]=meter.value.split('/')
    groups.update(numerator.valueAsNumber)
    const end=scope?.end||event.bar
    const range=end===event.bar?t('Takt ','Bar ')+end:t('Takte ','Bars ')+event.bar+'–'+end
    const same=ratio()===event.meter.meter
    const preview=role==='meterChange'&&scope.preview(time())
    save.textContent=preview?t('Vorschau','Preview'):t('Übernehmen','Apply')
    remove.textContent=role==='meterChange'&&scope.preview(removal(role))
      ?t('Entfernen …','Remove…'):t('Entfernen','Remove')
    const note=role==='meterChange'&&scope.blocked(time())?rebarLimit()
      :preview
      ?t('Prüfe die neuen Taktstriche und Haltebögen vor dem Speichern.',
        'Review the new barlines and ties before saving.')
      :same&&!event.meter.explicit
      ?t('Ein erneutes Setzen begrenzt einen früheren Taktwechsel.','Repeating the signature sets a boundary for an earlier change.')
      :t('Bei gleicher Taktlänge bleiben die Noten erhalten. Leere Takte werden angepasst.',
        'Equal-length meters keep all notes. Empty measures adjust to the new length.')
    choices.get('meterChange').panel.querySelector('.settingHint').textContent=range+t(' · Alle Systeme. ',' · All staves. ')+note
  }
  const number=el('input'),unit=el('select'),tap=el('button','tapTempo','Tap'),text=el('input')
  number.type='number'
  number.required=true
  number.min='1'
  number.max='4294967295'
  number.step='1'
  for(const value of [1,2,4,8,16,32,64,128]){
    for(const dots of ['','.','..']){
      const duration=value+dots
      const option=new Option(unitName(duration),duration)
      option.title='1/'+duration
      unit.add(option)
    }
  }
  text.placeholder=t('z. B. Allegro · optional','e.g. Allegro · optional')
  text.maxLength=320
  const stopTap=tapTempo(number,tap,refresh)
  const placement=el('select'),{beat,unit:beatUnit}=positionContext(event)
  placement.add(new Option(t('Taktanfang','Start of bar'),'bar'))
  if(event.beatTempo){
    const name=beat?t('Zählzeit ','Beat ')+beat+(beatUnit===4?'':' (1/'+beatUnit+')'):t('Ausgewählter Einsatz','Selected onset')
    placement.add(new Option(name,'beat'))
    if(event.beatTempo.explicit)placement.value='beat'
  }
  const atBeat=()=>placement.value==='beat'
  const tempoHere=()=>atBeat()?event.beatTempo:event.tempo
  const tempo=()=>({action:'tempo',bpm:number.valueAsNumber,unit:unit.value,label:text.value.trim(),
    ...(atBeat()?{atBeat:true}:{})})
  const tempoFields=event.beatTempo?[field('localTempoPlacement',t('Ab','From'),placement)]:[]
  add('tempo',[...tempoFields,field('localTempoLabel',t('Bezeichnung','Tempo text'),text),
    field('localUnit',t('Notenwert','Beat unit'),unit),field('localTempo',t('Schläge pro Minute','Beats per minute'),number,tap)],
    t(event.beatTempo?'Für alle Stimmen. Tippe auf „Tap“, um das Tempo vorzugeben.':'Ab Takt '+event.bar+' für alle Stimmen. Tippe auf „Tap“, um das Tempo vorzugeben.',
      event.beatTempo?'For all parts. Tap in time to set the tempo.':'From bar '+event.bar+' for all parts. Tap in time to set the tempo.'),number,!!event.tempo,
    ()=>!tempoHere().readOnly&&number.validity.valid&&Array.from(text.value.trim()).length<=160&&
      (!tempoHere().explicit||['unit','bpm','label'].some(k=>tempoHere()[k]!==tempo()[k])),tempo)
  // Keep separate drafts for the barline and the chosen onset.
  const drafts=new Map()
  const tempoHint=choices.get('tempo').panel.querySelector('.settingHint')
  const defaultHint=tempoHint.textContent
  let location=placement.value
  function loadTempo(){
    const readOnly=!!tempoHere()?.readOnly
    for(const control of [number,text,unit,tap])control.disabled=readOnly
    tempoHint.textContent=readOnly?t('Diese Tempoangabe stammt aus einer anderen Stimme. Öffne die Gesamtpartitur, um sie zu ändern.',
      'This tempo belongs to another part. Open the full score to edit it.'):defaultHint
    choices.get('tempo').focus=readOnly?placement:event.tempo?number:choices.get('tempo').button
    const data=drafts.get(placement.value)??tempoHere()
    number.value=data?.bpm??''
    unit.value=data?.unit||'4'
    text.value=data?.label||''
  }
  loadTempo()
  placement.onchange=()=>{
    stopTap()
    number.oninput()
    drafts.set(location,{bpm:number.value,unit:unit.value,label:text.value})
    location=placement.value
    loadTempo()
    refresh()
  }
  const mode=el('select'),label=el('input')
  mode.add(new Option(t('Fortlaufende Buchstaben','Automatic lettering'),'auto'))
  mode.add(new Option(t('Eigene Bezeichnung','Custom label'),'text'))
  label.value=event.rehearsal?.value||''
  label.maxLength=80
  label.placeholder=t('z. B. Refrain','e.g. Chorus')
  mode.value=label.value?'text':'auto'
  const name=field('localRehearsalLabel',t('Abschnittsname','Section name'),label)
  const automatic=()=>mode.value==='auto'
  const rehearsal=()=>({action:'rehearsal',value:automatic()?'':label.value.trim(),automatic:automatic()})
  add('rehearsal',[field('localRehearsal',t('Probenzeichen','Rehearsal mark'),mode),name],
    t('Über dem obersten System am Taktanfang. Die Buchstaben werden beim Einfügen und Entfernen neu gezählt.',
      'Above the first staff at the barline. Letters update when you insert or remove marks.'),
    mode,!!event.rehearsal,()=>automatic()?!event.rehearsal.automatic:
      !!label.value.trim()&&label.value.trim()!==event.rehearsal.value&&Array.from(label.value.trim()).length<=40,
    rehearsal,!!(event.rehearsal?.value||event.rehearsal?.automatic))
  name.hidden=automatic()||!event.rehearsal
  mode.onchange=()=>{
    name.hidden=automatic()
    if(!name.hidden)label.select()
    refresh()
  }
  remove.onclick=()=>{if(!remove.hidden)confirm(removal(role,atBeat()))}
  form.oninput=refresh
  form.onsubmit=e=>{e.preventDefault();if(!save.disabled)confirm(choices.get(role).read())}
  form.append(tabs,panels,controls)
  modal(t('Wechsel · Takt ','Changes · Bar ')+event.bar,[form],'scoreSettings localChanges',stopTap)
  show(initial||'clef')
}
