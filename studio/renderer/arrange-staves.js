import {el,icon,t,modal,dismiss} from './ui.js'
import {barName} from './measure-range.js'
import {displayPitch,unpack} from './notation.js'
import {positionContext,sameBeat} from './selection-context.js'

function rowName({name,number}){
  if(name==='upper')return t('Oben','Upper')
  if(name==='lower')return t('Unten','Lower')
  if(name==='melody')return t('Melodie','Melody')
  return name+(number?' · '+number:'')
}

function notes(pitches){
  if(!pitches.length)return t('Pause','Rest')
  return pitches.map(p=>{
    const label=displayPitch(p)
    return t(label.replace(/^B(♭?)/,(_,flat)=>flat?'B':'H'),label)
  }).join(' ')
}

function sameRhythm(a,b){
  return a.length===b.length&&a.every((e,i)=>{
    const next=b[i],x=e.tuplet,y=next.tuplet
    return sameBeat(e.onset,next.onset)&&e.duration===next.duration&&e.durationTicks===next.durationTicks&&
      x?.actual===y?.actual&&x?.normal===y?.normal&&x?.index===y?.index&&x?.count===y?.count
  })
}

// Show one real attack at a time. Empty staves need no common subdivision.
// The native preview checks notation, ties and the full source before editing.
function examples(grid,block,explode){
  const {streams,events,top,bottom}=block
  if(events.some(e=>e.drums))return t('Wähle Notenzeilen ohne Schlagzeug.','Choose staves without percussion.')
  if(streams.length!==bottom-top+1||events.some(e=>e.voiceCount>1))return t(
    'Wähle Zeilen mit jeweils einer Stimme.','Choose staves with one voice each.')
  const labels=new Set(grid.labels.slice(block.start,block.end+1))
  if(grid.hiddenRests?.some(e=>streams.includes(e.stream)&&labels.has(e.bar)))return t(
    'Blende zuerst die Pausen im Bereich ein.','Show the hidden rests in these bars first.')

  const bars=new Map()
  for(const event of events){
    if(!bars.has(event.bar))bars.set(event.bar,streams.map(()=>[]))
    bars.get(event.bar)[streams.indexOf(event.stream)].push(event)
  }
  const result=[]
  for(const [bar,rows] of bars){
    const where=barName({bar,endBar:bar})+' · '
    if(explode){
      const busy=rows.findIndex((line,i)=>i>0&&line.some(e=>e.pitches.length||!e.freeRest))
      if(busy!==-1)return where+rowName(grid.rows[top+busy])+t(
        ' muss ausschließlich freie Pausen enthalten.',' must contain only unmarked rests.')
    }else if(rows.some(line=>line.some(e=>e.chord||e.pitches.length>1)))return where+t(
      'Zum Zusammenführen braucht jede Zeile Einzeltöne oder Pausen.',
      'Use single notes or rests on each staff to combine them.')
    const active=rows.map(line=>line.some(e=>e.pitches.length))
    const pattern=rows[active.indexOf(true)]
    if(!pattern)continue
    if(rows.some((line,i)=>line!==pattern&&active[i]&&!sameRhythm(pattern,line)))return where+t(
      'Die Zeilen mit Noten brauchen denselben Rhythmus.','Staves with notes need the same rhythm.')
    for(let i=0;i<pattern.length;i++){
      const before=rows.map((line,n)=>active[n]?line[i].pitches:[])
      const chord=before.flat().sort((a,b)=>unpack(b).midi-unpack(a).midi)
      if(!chord.length)continue
      if(chord.length>rows.length)return where+(chord.length>4?
        t('Akkorde mit mehr als vier Tönen lassen sich hier nicht verteilen.',
          'Use chords with no more than four notes.'):
        t('Wähle für diesen Akkord mindestens '+chord.length+' Zeilen.',
          'Select at least '+chord.length+' staves for this chord.'))
      if(new Set(chord.map(p=>unpack(p).midi)).size!==chord.length)return where+t(
        'Zwei Töne klingen gleich. Wähle unterschiedliche Tonhöhen.',
        'Two notes sound the same. Choose distinct pitches.')
      const after=rows.map((_,n)=>explode?chord.slice(n,n+1):n?[]:chord)
      result.push({event:pattern[i],before,after,chord})
    }
  }
  if(!block.partial){
    if(explode&&!result.some(e=>e.chord.length>1))return t(
      'Wähle oben eine Zeile mit Akkorden.','Choose a top staff with chords.')
    if(!result.length)return t('Die Auswahl enthält nur Pausen.','The selection contains only rests.')
  }
  return result
}

function picker(label,id,values,value){
  const box=el('label','settingField'),input=el('select')
  input.id='arrange'+id
  for(const [key,name] of values)input.add(new Option(name,key))
  input.value=value
  box.append(el('span','',label),input)
  return box
}

function step(id,label,click){
  const button=el('button')
  button.id='arrange'+id
  button.type='button'
  button.title=label
  button.setAttribute('aria-label',label)
  button.append(icon('chevron'))
  button.onclick=click
  return button
}

export function arrangeStavesDialog({grid,range,review,errorText}){
  let {top,bottom,start,end}=range
  if(top===bottom){
    if(bottom+1<grid.rows.length)bottom++
    else if(top>0)top--
  }
  const form=el('form','settingsForm arrangeForm'),fields=el('div','arrangeFields')
  const rows=grid.rows.map((r,i)=>[i,(i+1)+' · '+rowName(r)])
  const first=grid.select({row:top,k:start},{row:bottom,k:end})
  const combine=first?.events.some(e=>e.pitches.length)&&!first.events.some(e=>e.chord||e.pitches.length>1)
  fields.append(picker(barName(range),'Operation',[
    ['explode',t('Verteilen','Distribute')],['implode',t('Zusammenführen','Combine')]
  ],combine?'implode':'explode'),picker(t('Oberste Zeile','Top staff'),'Top',rows,top),
    picker(t('Unterste Zeile','Bottom staff'),'Bottom',rows,bottom))
  const [mode,upper,lower]=fields.querySelectorAll('select')
  const hint=el('small'),example=el('div','arrangeExample'),header=el('div','arrangeHeader')
  const position=el('strong'),counter=el('span'),list=el('div')
  list.id='arrangeRows'
  list.setAttribute('aria-live','polite')
  const prev=step('Previous',t('Voriger Einsatz','Previous onset'),()=>showSample(at-1))
  const next=step('Next',t('Nächster Einsatz','Next onset'),()=>showSample(at+1))
  header.append(position,prev,counter,next)
  example.append(header,list)
  const error=el('div','errorText'),controls=el('div','settingControls')
  error.id='arrangeError'
  error.setAttribute('role','alert')
  const cancel=el('button','',t('Abbrechen','Cancel')),submit=el('button','primary',t('Vorschau','Preview'))
  cancel.id='arrangeCancel'
  cancel.type='button'
  cancel.onclick=dismiss
  submit.id='arrangeReview'
  controls.append(cancel,submit)
  form.append(fields,hint,example,error,controls)

  let block,samples,at,version=0
  function showSample(i){
    const {event,before,after}=samples[i]
    at=i
    const {bar,beat}=positionContext(event)
    position.textContent=barName({bar,endBar:bar})+(beat?t(' · Zählzeit ',' · Beat ')+beat:'')
    counter.textContent=(at+1)+' / '+samples.length
    prev.disabled=!at
    next.disabled=at===samples.length-1
    list.replaceChildren(...before.map((pitches,n)=>{
      const row=el('div','arrangeRow'),staff=el('span','',rowName(grid.rows[block.top+n]))
      row.dataset.row=block.top+n
      staff.title=staff.textContent
      row.append(staff,el('span','arrangeBefore',notes(pitches)),icon('arrow'),
        el('strong','arrangeAfter'+(after[n].length?'':' silent'),notes(after[n])))
      return row
    }))
  }
  function update(){
    const explode=mode.value==='explode'
    hint.textContent=explode?t(
      'Der höchste Ton bleibt oben. Die weiteren Töne folgen abwärts. Fehlende Töne werden zu Pausen.',
      'The highest note stays on top. Lower notes go to the staves below. Missing notes become rests.'):
      t('Einzeltöne im gleichen Rhythmus bilden oben Akkorde. Die übrigen Zeilen erhalten Pausen.',
        'Single notes in the same rhythm form chords on the top staff. The other staves get rests.')
    const a=Number(upper.value),b=Number(lower.value)
    block=b>a&&b-a<4?grid.select({row:a,k:start},{row:b,k:end}):null
    const result=block?examples(grid,block,explode):t(
      'Wähle zwei bis vier benachbarte Zeilen in Partiturreihenfolge.',
      'Choose two to four adjacent staves in score order.')
    error.textContent=typeof result==='string'?result:''
    submit.disabled=!!error.textContent
    samples=Array.isArray(result)?result:[]
    example.hidden=!samples.length
    if(samples.length)showSample(Math.max(0,samples.findIndex(s=>s.chord.length>1)))
    else list.replaceChildren()
  }
  form.onchange=update
  form.onkeydown=e=>{
    if((e.metaKey||e.ctrlKey)&&e.key==='Enter'&&!e.isComposing){
      e.preventDefault()
      if(!e.repeat)submit.click()
    }
  }
  function show(){
    version++
    modal(t('Akkorde','Chords'),[form],'scoreSettings arrangeStavesDialog')
    form.inert=false
    if(version===1)update()
    else error.textContent=''
    if(version===1)mode.focus()
    else submit.focus()
  }
  form.onsubmit=async e=>{
    e.preventDefault()
    if(form.inert||submit.disabled||!block)return
    const current=version
    const active=()=>current===version&&form.isConnected&&!!form.closest('dialog')?.open
    if(!active())return
    form.inert=true
    error.textContent=''
    try{await review(mode.value,block,show,active)}
    catch(e){if(active())error.textContent=errorText(e)}
    finally{if(active()){form.inert=false;submit.focus()}}
  }
  show()
}
