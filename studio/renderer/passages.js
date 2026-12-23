import {el,t,modal,dismiss,icon} from './ui.js'
import {displayPitch} from './notation.js'
import {field,keyMenu,keyName} from './settings.js'
import {keyAt} from './changes.js'
import {divisionName,divisionChange} from './rhythm.js'
import {positionContext} from './selection-context.js'
import {positionLabel} from './selection-menu.js'
import {valueTicks} from './entry-grid.js'
import {showPassagePreview} from './rebar-preview.js'

const barLabel=n=>t('Takt ','Bar ')+n
const voiceLabel=n=>t('Stimme ','Voice ')+n
const moveLabel=()=>t('Verschieben','Move')
const copyLabel=()=>t('Kopieren','Copy')
const address=({stream,bar,index})=>({stream,bar,index})
const selectedText=menu=>menu.selectedOptions[0]?.text
const option=([value,text])=>new Option(text,String(value))
function menu(values,initial){
  const node=el('select')
  node.append(...values.map(option))
  if(initial!==undefined)node.value=String(initial)
  return node
}
function button(label,click){
  const node=el('button','',label)
  node.type='button'
  node.onclick=click
  return node
}

function intervals(first,harmonies,hasNotes,withKeys=false){
  const names=t('Prime Sekunde Terz Quarte Quinte Sexte Septime Oktave None Dezime Undezime Duodezime Tredezime Quartdezime Doppeloktave',
    'Unison Second Third Fourth Fifth Sixth Seventh Octave Ninth Tenth Eleventh Twelfth Thirteenth Fourteenth Fifteenth').split(' ')
  const local=keyAt(first)??(!first.key?{key:'c',mode:'major'}:null)
  const methods=[['fixed',t('Festes Intervall','Fixed interval')]]
  if(!withKeys)methods.push(['diatonic',t('Diatonisch','Diatonic')])
  if(local)methods.push(['tonic',t('Nach Zieltonart','By target key')])
  const kind=menu(methods,withKeys&&local?'tonic':'fixed')
  const interval=menu(names.map((name,i)=>[i,name]),2)
  const quality=el('select')
  const target=keyMenu(local||{})
  for(const group of [...target.children])if(!group.firstElementChild?.value.endsWith('/'+local?.mode))group.remove()
  const direction=menu([['up',t('Aufwärts','Up')],['down',t('Abwärts','Down')]])
  const distance=field('interval',t('Intervall','Interval'),interval)
  const size=field('quality',t('Intervallart','Quality'),quality)
  const key=field('targetKey',t('Zieltonart','Target key'),target)
  const hint=el('small','settingHint')
  const nodes=[field('transposeBy',t('Methode','Method'),kind),field('direction',t('Richtung','Direction'),direction),
    distance,size,key,hint]
  const include=el('input')
  if(harmonies.length){
    const row=el('label','passageHarmony')
    include.type='checkbox'
    include.id='transposeHarmony'
    include.checked=true
    include.disabled=!hasNotes
    const caption=t('Akkordsymbole mittransponieren','Transpose chord symbols')
    const sample=harmonies.slice(0,3).join(' · ')+(harmonies.length>3?' …':'')
    row.append(include,el('span','',caption),el('small','',sample))
    nodes.push(row)
  }
  function update(){
    const fixed=kind.value==='fixed',byKey=kind.value==='tonic'
    key.hidden=!byKey
    distance.hidden=byKey
    size.hidden=!fixed
    const closest=direction.querySelector('[value=closest]')
    if(byKey&&!closest){
      direction.prepend(option(['closest',t('Kürzester Weg','Closest')]))
      direction.value='closest'
    }else if(!byKey)closest?.remove()
    if(fixed){
      const step=Number(interval.value)
      const normal=Math.floor(step/7)*12+[0,2,4,5,7,9,11][step%7]
      const perfect=[0,3,4].includes(step%7)
      const qualities=[[normal-(perfect?1:2),t('Vermindert','Diminished')],
        ...(!perfect?[[normal-1,t('Klein','Minor')]]:[]),
        [normal,perfect?t('Rein','Perfect'):t('Groß','Major')],[normal+1,t('Übermäßig','Augmented')]]
      quality.replaceChildren(...qualities.filter(([n])=>n>=0&&n<=24&&(step||n)).map(option))
      quality.value=String(normal||1)
    }
    if(withKeys){
      key.classList.add('wide')
      hint.textContent=t('Alle tonalen Notenzeilen und Tonartwechsel folgen demselben Intervall. Ab dem nächsten Takt nach der Auswahl gilt wieder die ursprüngliche Tonart.',
        'All pitched staves and key changes move by the same interval. The original key resumes after the selection.')
      return
    }
    hint.textContent=byKey?t('Die Tonart am Anfang bestimmt das Intervall für die ganze Auswahl. Vorzeichnungen bleiben stehen.',
      'The opening key determines the interval for the entire selection. Key signatures stay in place.'):
      fixed?t('Alle Töne werden um dasselbe Intervall versetzt. Vorzeichnungen bleiben stehen.',
        'All pitches move by the same interval. Key signatures stay in place.'):
        t('Jeder Ton folgt der örtlichen Tonart. Chromatische Veränderungen bleiben erhalten.',
          'Each note follows its local key. Alterations to scale degrees are preserved.')
  }
  interval.onchange=kind.onchange=update
  update()
  return {nodes,read(){
    const sign=direction.value==='up'?1:-1
    const change=withKeys?{action:'transposeBars'}:{action:'range',operation:'interval'}
    if(kind.value==='tonic'){
      change.targetKey=target.value.split('/')[0]
      change.direction=direction.value
    }else{
      change.steps=sign*Number(interval.value)
      if(kind.value==='fixed')change.semitones=sign*Number(quality.value)
    }
    const label=kind.value==='tonic'?selectedText(target):selectedText(interval)+' · '+
      (kind.value==='fixed'?selectedText(quality):selectedText(kind))
    const details=[label,selectedText(direction)]
    if(harmonies.length){
      change.includeHarmony=include.checked
      details.push(include.checked?t('Mit Akkordsymbolen','With chord symbols'):
        t('Akkordsymbole unverändert','Chord symbols unchanged'))
    }
    return {change,description:details.join(' · ')}
  }}
}

function chordSymbols(events){
  return events.flatMap(e=>e.postMarks.filter(m=>m?.kind==='harmony'&&m.root).map(m=>m.value))
}

// A whole-bar transposition owns the common key. It has no stream, voice
// or individual chord head in its address, even for a single printed note.
export function transposeBarsDialog({range,label,partial,preview,errorText}){
  const events=range.events.filter(e=>!e.drums)
  const first=events.find(e=>e.bar===range.bar&&keyAt(e))
  if(!first)throw new Error('Choose a passage starting in a major or minor key.')
  const {key,mode}=keyAt(first)
  const form=el('form','settingsForm passageForm')
  const legend=el('div','passageOrigin',label+' · '+keyName(key,mode))
  const fields=el('fieldset'),controls=el('div','settingControls')
  const harmonies=chordSymbols(events)
  const options=intervals(first,harmonies,true,true)
  fields.append(...options.nodes)
  if(partial&&harmonies.length)fields.append(el('small','settingHint',
    t('Die Begleitung spielt das letzte Akkordsymbol bis zum nächsten Symbol weiter, auch über die Auswahl hinaus.',
      'Accompaniment continues the last chord until the next symbol, even beyond the selection.')))
  const cancel=button(t('Abbrechen','Cancel'),dismiss)
  const next=el('button','primary',t('Vorschau','Preview'))
  next.id='passagePreview'
  const error=el('div','errorText')
  error.setAttribute('role','alert')
  controls.append(cancel,next)
  form.append(legend,fields,error,controls)
  const show=()=>{
    modal(t('Mit Tonart transponieren','Transpose with key signatures'),[form],'scoreSettings passageDialog')
    form.querySelector('#setting-targetKey')?.focus()
  }
  function refresh(){
    error.textContent=''
    const {change}=options.read()
    next.disabled=change.targetKey===key&&change.direction==='closest'
  }
  form.onchange=refresh
  form.onsubmit=async e=>{
    e.preventDefault()
    if(next.disabled||form.inert)return
    const {change,description}=options.read()
    const {bar,endBar}=range
    form.inert=true
    try{
      await preview({...change,bar,endBar},label+' · '+description,show,()=>form.isConnected)
    }catch(e){if(form.isConnected)error.textContent=errorText(e)}
    finally{form.inert=false}
  }
  refresh()
  show()
}

function spelling(){
  const choice=menu([['key',t('Nach Tonart','Follow key')],['flats',t('Mit Be schreiben','Respell with flats')],['sharps',t('Mit Kreuzen schreiben','Respell with sharps')]])
  const mode=field('spelling',t('Vorzeichen','Accidentals'),choice)
  mode.classList.add('wide')
  const hint=el('small','settingHint',t('Die Tonhöhen bleiben gleich. Die Schreibweise ändert sich auch in Akkorden und Vorschlägen. Wähle gebundene Töne vollständig aus.',
    'Pitches stay the same, including in chords and grace notes. Select tied notes in full.'))
  return {nodes:[mode,hint],read:()=>({change:{action:'range',operation:'respell',spelling:choice.value},
    description:selectedText(choice)})}
}

function rests(){
  const label=t('Pausen nach Schlaggruppen zusammenfassen','Group rests by beat')
  const heading=el('strong','wide',label)
  const hint=el('small','settingHint',t('Benachbarte freie Pausen innerhalb eines Takts zusammenfassen. Noten, Pausen mit Zeichen und rhythmische Teilungen bleiben erhalten.',
    'Combine adjacent free rests within each bar. Keep notes, marked rests and tuplets in place.'))
  return {nodes:[heading,hint],read:()=>({change:{action:'range',operation:'regroupRests'},description:label})}
}

function voices(events){
  const first=events[0],source=first.voice||1
  const limit=events.reduce((n,event)=>Math.min(n,(event.voiceCount||1)+1),4)
  const operation=menu([['moveToVoice',t('Auswahl verschieben','Move selection')],['swapVoices',t('Ganze Takte tauschen','Exchange whole bars')]])
  const voice=menu(Array.from({length:limit},(_,i)=>i+1).filter(n=>n!==source).map(n=>[n,voiceLabel(n)]))
  const hint=el('small','settingHint')
  operation.onchange=()=>{hint.textContent=operation.value==='swapVoices'?
    t('Beide Stimmen tauschen ihren gesamten Inhalt in allen berührten Takten.','The two voices exchange all their music in every selected bar.'):
    t('Die Auswahl wechselt auf derselben Zählzeit in freie Pausen. Eine fehlende nächste Stimme wird angelegt.',
      'The selection moves to free rests at the same beat. The next voice is created if needed.')}
  operation.onchange()
  return {nodes:[field('voiceOperation',t('Aktion','Action'),operation),field('targetVoice',t('Zielstimme','Target voice'),voice),hint],
    read:()=>({change:{action:operation.value,voice:Number(voice.value)},
      description:selectedText(operation)+' · '+voiceLabel(source)+(operation.value==='swapVoices'?' ↔ ':' → ')+voice.value})}
}

function grouping(events,ratio){
  const original=events[0].tuplet
  const presets=Array.from({length:8},(_,i)=>divisionChange('',i+2))
  const choices=presets.map(g=>[g.actual,divisionName(g)+' · '+g.actual+' : '+g.normal])
  const match=presets.find(g=>g.actual===original?.actual&&g.normal===original.normal)
  choices.push(['custom',t('Eigenes Verhältnis','Custom ratio')])
  if(original)choices.push(['plain',t('Reguläre Notenwerte','Regular values')])
  const preset=menu(choices,ratio??(original?match?.actual||'custom':3))
  function number(min,value){
    const node=el('input')
    node.type='number'
    node.min=String(min)
    node.max='128'
    node.required=true
    node.value=String(value)
    return node
  }
  const a=number(2,original?.actual||3),b=number(1,original?.normal||2)
  const hint=el('small','settingHint')
  const kind=field('rhythm',t('Teilung','Tuplet'),preset)
  kind.classList.add('wide')
  const left=field('actual',t('Teile','Notes'),a),right=field('normal',t('statt','in place of'),b)
  function read(){
    if(preset.value==='custom')return {actual:a.valueAsNumber,normal:b.valueAsNumber}
    if(preset.value==='plain')return {actual:1,normal:1}
    return presets.find(g=>g.actual===Number(preset.value))
  }
  function update(){
    left.hidden=right.hidden=a.disabled=b.disabled=preset.value!=='custom'
    const {actual,normal}=read()
    const total=events.reduce((sum,e)=>sum+valueTicks(e.duration),0)
    const beats=total*normal/actual/128
    const length=Number.isFinite(beats)?t('Dauer in Vierteln','Duration in quarters')+' · '+Number(beats.toFixed(3))+' — ':''
    hint.textContent=length+t('Alle Töne und Pausen bleiben erhalten. Zum Verlängern sind nachfolgende freie Pausen nötig.',
      'All pitches and rests are retained. Longer groups need free rests immediately afterwards.')
  }
  preset.onchange=a.oninput=b.oninput=update
  update()
  return {nodes:[kind,left,right,hint],read(){
    const {actual,normal}=read()
    return {change:{action:'range',operation:'regroup',actual,normal},
      description:actual===1?selectedText(preset):divisionName({actual,normal})+' · '+actual+' : '+normal}
  }}
}

function dynamics(events,index,summary){
  const first=events[0],last=events.at(-1),byStaff=new Map()
  const sequence=[]
  for(const event of events){
    if(event.dynamic)sequence.push(event.dynamic)
    if(event.hairpinEnd)sequence.push(icon(event.hairpinDirection==='crescendo'?'cresc':'dim'))
  }
  if(!sequence.length||first.drums)return
  for(const e of index.ordered){
    if(e.stream===first.stream||e.drums||e.box.k<first.box.k||e.box.k>last.box.k)continue
    if(!byStaff.has(e.stream)){
      const {part}=positionContext(e,summary)
      const staff=summary.parts.find(p=>p.streams.includes(e.stream))
      const name=!staff||staff.streams.length===1?part:part+' · '+t('Zeile ','Staff ')+(staff.stream_staves?.[e.stream]??staff.streams.indexOf(e.stream)+1)
      byStaff.set(e.stream,{name,voices:new Set()})
    }
    byStaff.get(e.stream).voices.add(e.voice||1)
  }
  if(!byStaff.size)return
  function voiceChoice({voices}){
    const available=[...voices].sort()
    return menu(available.map(n=>[n,voiceLabel(n)]),voices.has(first.voice)?first.voice:available[0])
  }
  const flow=el('div','dynamicSequence')
  for(const entry of sequence)flow.append(entry,' ')
  flow.setAttribute('role','img')
  flow.setAttribute('aria-label',events.flatMap(e=>[e.dynamic,e.hairpinEnd&&
    (e.hairpinDirection==='crescendo'?'Crescendo':'Decrescendo')]).filter(Boolean).join(' · '))
  const hint=el('small','settingHint',t('Nur Dynamikzeichen und Gabeln auf dieselben Zählzeiten kopieren. Abweichende Zeichen am Ziel bleiben geschützt.',
    'Copy only dynamics and hairpins to the same beats. Conflicting markings at the destination are protected.'))
  const copy=targets=>{
    if(!targets.length)throw new Error(t('Wähle mindestens eine Zielzeile.','Choose at least one destination staff.'))
    const assignments=targets.map(({stream,voice})=>({stream,voice:Number(voice.value)}))
    const names=targets.map(({name,voice})=>name+(targets.length===1||voice.options.length>1?' · '+selectedText(voice):''))
    return {change:{action:'copyDynamics',to:targets.length===1?assignments[0]:assignments},
      description:t('Dynamik → ','Dynamics → ')+names.join(', ')}
  }
  if(byStaff.size===1){
    const [stream,destination]=byStaff.entries().next().value
    const staff=menu([[stream,destination.name]]),voice=voiceChoice(destination)
    return {nodes:[flow,field('dynamicStaff',t('Zielzeile','Destination staff'),staff),
      field('dynamicVoice',t('Zielstimme','Destination voice'),voice),hint],
      read:()=>copy([{stream,voice,name:destination.name}])}
  }
  const group=el('div','dynamicDestinations wide')
  group.setAttribute('role','group')
  group.setAttribute('aria-label',t('Zielzeilen','Destination staves'))
  const header=el('div','dynamicHeader wide'),count=el('strong')
  count.setAttribute('aria-live','polite')
  const rows=[]
  const chosen=()=>rows.filter(r=>r.check.checked)
  const all=button('',()=>{
    const checked=chosen().length!==rows.length
    for(const row of rows)row.check.checked=checked
    rows[0].check.dispatchEvent(new Event('change',{bubbles:true}))
  })
  all.id='dynamicAll'
  header.append(count,all)
  function update(){
    const n=chosen().length
    count.textContent=t('Zielzeilen','Destination staves')+' · '+n+' / '+rows.length
    all.textContent=n===rows.length?t('Alle abwählen','Clear all'):t('Alle auswählen','Select all')
    for(const {row,voice,check} of rows){
      row.classList.remove('invalid')
      voice.disabled=!check.checked
    }
  }
  for(const [stream,destination] of byStaff){
    const row=el('div','dynamicRow'),label=el('label'),check=el('input')
    const {name}=destination,voice=voiceChoice(destination)
    check.type='checkbox'
    check.value=stream
    check.checked=rows.length===0
    check.onchange=voice.onchange=update
    voice.dataset.stream=stream
    voice.setAttribute('aria-label',t('Stimme für ','Voice for ')+name)
    voice.hidden=voice.options.length===1&&voice.value==='1'
    label.append(check,el('span','',name))
    row.append(label,voice)
    group.append(row)
    rows.push({row,stream,name,check,voice})
  }
  update()
  return {nodes:[flow,header,group,hint],read:()=>copy(chosen()),
    describeError(e,translate){
      const match=/^Destination (\d+): (.+)$/.exec(e.message)
      const entry=match&&chosen()[Number(match[1])-1]
      if(!entry)return translate(e)
      entry.row.classList.add('invalid')
      entry.row.scrollIntoView({block:'nearest'})
      return entry.name+' · '+translate(new Error(match[2]))
    }}
}

export function exchangeLabel(first,event,offset,summary){
  const start=offset?{...event,onset:event.onset+offset}:event
  return positionLabel(first,summary)+' ↔ '+positionLabel(start,summary)
}

function destinations({first,initial,index,summary,cut,exchange,offset=0}){
  const operation=menu([['place',copyLabel()],['move',moveLabel()],['exchange',t('Tauschen','Exchange')]],
    exchange?'exchange':cut?'move':'place')
  const scale=menu([['same',t('Unverändert','Original')],['half',t('Halbiert','Half')],['double',t('Verdoppelt','Double')]])
  const names=new Map()
  for(const event of index.ordered)if(!names.has(event.stream)){
    const {part}=positionContext(event,summary)
    names.set(event.stream,part==='melody'?t('Melodie','Melody'):part===event.stream?part:part+' · '+event.stream)
  }
  const stream=menu([...names],initial.stream)
  const bar=el('select'),start=el('select'),delay=el('select')
  const rest=field('offset',t('Einsatz in der Pause','Start within rest'),delay)
  const point=field('targetEvent',t('Zählzeit und Stimme','Beat and voice'),start)
  const action=field('placement',t('Aktion','Action'),operation),durations=field('scale',t('Notenwerte','Durations'),scale)
  const hint=el('small','settingHint')
  function updateAction(){
    const swapping=operation.value==='exchange'
    durations.hidden=scale.disabled=swapping
    action.classList.toggle('wide',swapping)
    hint.textContent=swapping?t('Beide Stellen tauschen den Platz. Die Auswahl bestimmt, wie viel Musik am Ziel zurückwandert.',
      'Both passages change places. The selection determines the duration exchanged at the destination.'):
      t('Belegte Stellen werden vor dem Ersetzen gesondert angezeigt.',
        'Occupied destinations are flagged for review before replacing music.')
  }
  operation.onchange=updateAction
  updateAction()
  function updateDelay(preferred=0){
    const event=index.byID.get(start.value)
    const length=event?.freeRest&&!event.tuplet?(event.durationTicks??valueTicks(event.duration)):0
    rest.hidden=length<=4
    point.classList.toggle('wide',rest.hidden)
    delay.replaceChildren()
    for(let i=0;i<length;i+=4){
      const {beat,unit}=positionContext({...event,onset:event.onset+i},summary)
      const text=beat?t('Zählzeit ','Beat ')+beat+(unit===4?'':' (1/'+unit+')'):'+'+i+'/512'
      delay.add(new Option(text,String(i)))
    }
    if([...delay.options].some(o=>+o.value===preferred))delay.value=String(preferred)
  }
  function updateStart(preferred){
    const items=index.ordered.filter(e=>e.stream===stream.value&&e.bar===bar.value&&
      (stream.value!==first.stream||(e.voice||1)===(first.voice||1)))
    start.replaceChildren()
    for(const event of items){
      const {beat,voice}=positionContext(event,summary)
      const label=[beat||'#'+(event.index+1),event.pitches.map(displayPitch).join(' ')||t('Pause','Rest'),
        event.voiceCount&&voiceLabel(voice)].filter(Boolean).join(' · ')
      start.add(new Option(label,event.id))
    }
    if(preferred&&items.includes(preferred))start.value=preferred.id
    updateDelay(preferred?offset:0)
  }
  function updateBars(preferred){
    const bars=new Set(index.ordered.filter(e=>e.stream===stream.value&&
      (stream.value!==first.stream||(e.voice||1)===(first.voice||1))).map(e=>e.bar))
    const label=bar.value||initial.bar
    bar.replaceChildren(...[...bars].map(n=>option([n,barLabel(n)])))
    if(bars.has(label))bar.value=label
    updateStart(preferred)
  }
  stream.onchange=()=>updateBars()
  bar.onchange=()=>updateStart()
  start.onchange=()=>updateDelay()
  updateBars(initial)
  return {nodes:[action,durations,
    field('targetStaff',t('Zielsystem','Target staff'),stream),field('targetBar',t('Zieltakt','Target bar'),bar),point,rest,hint],
    read(){
      const event=index.byID.get(start.value)
      if(!event)throw new Error('Choose a valid paste destination.')
      const to=address(event)
      if(+delay.value)to.offset=+delay.value
      const change={action:'range',operation:operation.value,to}
      if(operation.value==='exchange')return {change,description:exchangeLabel(first,event,to.offset,summary)}
      if(scale.value!=='same')change.scale=scale.value
      return {change,description:[selectedText(operation),change.scale&&selectedText(scale),barLabel(to.bar)].filter(Boolean).join(' · ')}
    }}
}

export function passageDialog({current,index,events,tab,initial,cut,offset,ratio,check,apply,errorText}){
  const first=events[0],last=events.at(-1),summary=current.summary
  const form=el('form','settingsForm passageForm')
  const endBeat=positionContext(last,summary).beat
  const endLabel=[last.bar!==first.bar&&barLabel(last.bar),endBeat&&t('Zählzeit ','Beat ')+endBeat].filter(Boolean).join(' · ')
  const legend=el('div','passageOrigin',positionLabel(first,summary)+(first===last?'':(endLabel?' → '+endLabel:'')+' · '+events.length+t(' Positionen',' positions')))
  const tabs=el('div','changeTabs'),controls=el('div','settingControls')
  const panels=new Map(),error=el('div','errorText')
  error.setAttribute('role','alert')
  const cancel=button(t('Abbrechen','Cancel'),dismiss)
  const preview=el('button','primary',t('Vorschau','Preview'))
  preview.id='passagePreview'
  controls.append(cancel,preview)
  form.append(legend,tabs)
  let currentTab
  function select(id){
    currentTab=id
    error.textContent=''
    for(const [name,{toggle,panel}] of panels){
      toggle.setAttribute('aria-pressed',String(name===id))
      panel.hidden=panel.disabled=name!==id
    }
  }
  function add(id,label,{nodes,read,describeError}){
    const toggle=button(label,()=>select(id)),panel=el('fieldset')
    toggle.dataset.passage=id
    tabs.append(toggle)
    panel.append(...nodes)
    form.append(panel)
    panels.set(id,{panel,toggle,read,describeError})
  }
  const direct=tab==='dynamics'
  if(!initial&&!direct){
    const hasNotes=events.some(e=>e.pitches.length)
    const harmonies=chordSymbols(events)
    if(hasNotes||harmonies.length)add('interval',t('Transponieren','Transpose'),intervals(first,harmonies,hasNotes))
    if(first.bar===last.bar&&(first!==last||first.tuplet))add('regroup',t('Rhythmus','Rhythm'),grouping(events,ratio))
    if(hasNotes)add('respell',t('Schreibweise','Spelling'),spelling())
    if(events.some(e=>e.freeRest))add('regroupRests',t('Pausen','Rests'),rests())
    add('voices',t('Stimmen','Voices'),voices(events))
  }
  if(!initial){
    const copy=dynamics(events,index,summary)
    if(copy)add('dynamics',t('Dynamik','Dynamics'),copy)
    else if(direct)throw new Error(t('An dieser Stelle gibt es keine andere Zielzeile.','There is no other destination staff here.'))
  }
  if(!direct)add('place',t('Übertragen','Transfer'),destinations({first,initial:initial||last.next||first,index,summary,cut,exchange:tab==='exchange',offset}))
  if(panels.size>=5)tabs.classList.add('twoRows')
  tabs.hidden=panels.size===1
  form.append(error,controls)
  const show=()=>modal(direct?t('Dynamik übertragen','Copy dynamics'):t('Auswahl bearbeiten','Edit selection'),[form],'scoreSettings passageDialog')
  form.onchange=()=>{error.textContent=''}
  form.onsubmit=async e=>{
    e.preventDefault()
    if(preview.disabled)return
    error.textContent=''
    preview.disabled=form.inert=true
    const valid=()=>form.isConnected
    try{
      const {change,description}=panels.get(currentTab).read()
      const request={...address(first),end:address(last),...change}
      const result=await check(request)
      if(valid()&&result)showPassagePreview({current,...result,description,back:show,apply:()=>apply(result.change)})
    }catch(e){if(valid())error.textContent=panels.get(currentTab).describeError?.(e,errorText)??errorText(e)}
    finally{preview.disabled=form.inert=false}
  }
  select(panels.has(tab)?tab:panels.keys().next().value)
  show()
}
