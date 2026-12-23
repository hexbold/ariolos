import {el,t,icon,modal,dismiss} from './ui.js'
import {unpack,displayPitch,letterPitch,pianoPitch} from './notation.js'

const steps='cdefgab',values=['1','2','4','8','16','32','64','128']
function name(pitch){
  const label=displayPitch(pitch)
  return t(label.replace(/^B(♭?)/,(_,flat)=>flat?'B':'H'),label)
}
function octave(pitch,n){
  if(n<0||n>9)return
  return pitch.replace(/[',]/g,'')+(n<3?','.repeat(3-n):"'".repeat(n-3))
}
function group(cls,label){
  const node=el('div',cls)
  node.setAttribute('role','group')
  node.setAttribute('aria-label',label)
  return node
}
function button(text,run,id,symbol){
  const b=el('button','',text)
  b.type='button'
  if(id)b.id=id
  if(symbol)b.prepend(icon(symbol))
  b.onclick=run
  return b
}
function choice(row,key,value,text,run){
  const b=button(text,run)
  b.dataset[key]=value
  row.append(b)
  return b
}
function press(b,on){b.setAttribute('aria-pressed',String(on))}

export function chooseGraces(event,currentIndex,apply,audition,check){
  const maxNotes=event.graceLimit??16
  const principal=event.pitches[0]
  if(!principal)return
  function nearest(step,ref){
    const pitch=letterPitch(step,event,ref,false)
    return octave(pitch,Math.max(0,Math.min(9,unpack(pitch).octave)))
  }
  // Use the upper diatonic neighbour, except at the highest written step.
  const main=unpack(principal)
  const next=main.octave===9&&main.step==='b'?'a':steps[(steps.indexOf(main.step)+1)%7]
  const notes=event.grace?.notes.map(({pitch,duration})=>({pitch,duration}))||[{pitch:nearest(next,principal),duration:'8'}]
  let kind=event.grace?.kind||'acciaccatura'
  let index=Number.isInteger(currentIndex)&&notes[currentIndex]?currentIndex:0
  const form=el('form','graceForm')
  const styles=group('graceStyles',t('Art des Vorschlags','Grace style'))
  for(const [type,label,detail] of [
    ['acciaccatura','Acciaccatura',t('Strich und Bogen','Slash and slur')],
    ['appoggiatura','Appoggiatura',t('Mit Bogen','With slur')],
    ['grace',t('Einfach','Plain'),t('Ohne Bogen','No slur')],
    ['slashedGrace',t('Durchgestrichen','Slashed'),t('Nur Strich','Slash only')],
  ]){
    const b=choice(styles,'graceKind',type,label,()=>{kind=type;draw()})
    b.append(el('small','',detail))
  }

  const title=t('Tonfolge','Sequence'),header=el('div','graceHeader')
  const count=el('small'),sequence=group('graceSequence',title)
  const add=button(t('Einfügen','Insert'),()=>insert(),'graceAdd','plus')
  add.title=t('Nach dem gewählten Ton einfügen','Insert after the selected note')
  const del=button(t('Löschen','Delete'),erase,'graceDelete','minus')
  del.title=t('Gewählten Vorschlag löschen','Delete the selected grace note')
  header.append(el('span','label',title),count,add,del)
  const line=el('div','graceLine'),target=el('div','graceTarget')
  target.append(icon('arrow'),el('strong','',name(principal)))
  target.title=t('Hauptnote','Main note')+' · '+event.pitches.map(name).join(' ')
  line.append(sequence,target)

  const pitchLabel=t('Tonhöhe','Pitch')
  const pitchRow=group('graceSteps',pitchLabel),options=el('div','graceOptions')
  for(const step of steps)choice(pitchRow,'graceStep',step,'',()=>setPitch(nearest(step,notes[index].pitch)))
  const alters=group('graceAlters',t('Vorzeichen','Accidentals'))
  for(const [alter,glyph,label] of [
    ['ff','♭♭',t('Doppel-Be','Double flat')],['f','♭',t('Be','Flat')],['','♮',t('Auflösen','Natural')],
    ['s','♯',t('Kreuz','Sharp')],['ss','♯♯',t('Doppelkreuz','Double sharp')],
  ]){
    const b=choice(alters,'graceAlter',alter||'natural',glyph,()=>setAlter(alter))
    b.setAttribute('aria-label',label)
    b.title=label
  }
  const lower=button('−',()=>shift(-12),'graceLower'),higher=button('+',()=>shift(12),'graceHigher')
  for(const [b,hint] of [[lower,t('Oktave tiefer','Octave down')],[higher,t('Oktave höher','Octave up')]]){
    b.title=hint
    b.setAttribute('aria-label',hint)
  }
  const octaveLabel=el('span'),octaves=group('graceOctaves',t('Oktave','Octave'))
  octaves.append(lower,octaveLabel,higher)
  options.append(alters,octaves)

  const durationLabel=t('Notenwert','Duration')
  const rhythm=el('div','graceRhythm'),durations=group('graceValues',durationLabel)
  const dots=group('graceDots',t('Punktierung','Dots'))
  for(const value of values)choice(durations,'graceDuration',value,'1/'+value,()=>setDuration(value))
  for(const n of [1,2]){
    const b=choice(dots,'graceDots',n,'·'.repeat(n),()=>setDuration(null,dotCount()===n?0:n))
    b.title=n===1?t('Punktiert','Dotted'):t('Doppelt punktiert','Double dotted')
    b.setAttribute('aria-label',b.title)
  }
  rhythm.append(durations,dots)
  const hint=el('small','graceHint',maxNotes<16?
    t('Damit jeder Vorschlag hörbar ist, erlaubt diese kurze Note höchstens '+maxNotes+' Vorschläge.',
      'This short note allows up to '+maxNotes+' grace notes so every attack can be heard.'):t('A–G/H Ton setzen · ⇧ + Buchstabe einfügen · ← → Auswahl · ↑ ↓ Halbton',
    'A–G set pitch · Shift + letter insert · ← → select · ↑ ↓ semitone'))
  const actions=el('div','graceActions')
  if(event.grace){
    const remove=button(t('Gruppe entfernen','Remove group'),()=>save({action:'grace',remove:true}),'graceRemove')
    remove.className='danger'
    actions.append(remove)
  }
  const submit=el('button','primary',t('Übernehmen','Apply'))
  submit.id='graceApply'
  submit.type='submit'
  actions.append(button(t('Abbrechen','Cancel'),dismiss,'graceCancel'),submit)
  const error=el('div','errorText')
  error.hidden=true
  error.setAttribute('role','alert')
  form.append(styles,header,line,el('div','label',pitchLabel),pitchRow,options,
    el('div','label',durationLabel),rhythm,hint,error,actions)

  function dotCount(){return notes[index].duration.split('.').length-1}
  function setDuration(value,n=dotCount()){
    notes[index].duration=(value||notes[index].duration.split('.')[0])+'.'.repeat(n)
    draw()
  }
  function setPitch(pitch){
    if(!pitch)return
    notes[index].pitch=pitch
    draw(true)
  }
  function setAlter(alter){
    const {step,octave:n}=unpack(notes[index].pitch)
    setPitch(octave(step+alter,n))
  }
  function shift(amount){
    const {pitch}=notes[index],p=unpack(pitch)
    if(Math.abs(amount)===12)return setPitch(octave(pitch,p.octave+amount/12))
    // Spell the pitch class on the piano, including for written octaves
    // outside the keyboard's A0–C8 range.
    const midi=p.midi+amount
    setPitch(octave(pianoPitch(60+midi%12,event.key),Math.floor(midi/12)-1))
  }
  function select(i){
    if(!notes[i])return
    index=i
    draw(true)
  }
  function insert(pitch=notes[index].pitch){
    if(notes.length>=maxNotes)return
    notes.splice(index+1,0,{pitch,duration:notes[index].duration})
    select(index+1)
  }
  function erase(){
    if(notes.length===1)return
    notes.splice(index,1)
    select(Math.min(index,notes.length-1))
  }
  function draw(sound=false){
    error.hidden=true
    const {pitch,duration}=notes[index],p=unpack(pitch)
    count.textContent=(index+1)+' / '+notes.length+(maxNotes<16?t(' · Max. ',' · Max ')+maxNotes:'')
    add.disabled=notes.length>=maxNotes
    submit.disabled=notes.length>maxNotes
    del.disabled=notes.length===1
    while(sequence.children.length>notes.length)sequence.lastChild.remove()
    notes.forEach((note,i)=>{
      const b=sequence.children[i]||choice(sequence,'graceIndex',i,'',()=>select(i))
      b.replaceChildren(el('strong','',name(note.pitch)),el('small','','1/'+note.duration))
      b.tabIndex=i===index?0:-1
      b.setAttribute('aria-label',t('Vorschlag ','Grace note ')+(i+1)+' · '+name(note.pitch)+' · 1/'+note.duration)
      press(b,i===index)
    })
    for(const b of styles.children)press(b,b.dataset.graceKind===kind)
    for(const b of pitchRow.children){
      const step=b.dataset.graceStep,next=nearest(step,pitch)
      b.textContent=name(next).replace(/\d+$/,'')
      b.title=name(next)
      press(b,p.step===step)
    }
    for(const b of alters.children)press(b,b.dataset.graceAlter===(p.alter||'natural'))
    lower.disabled=p.octave===0
    higher.disabled=p.octave===9
    octaveLabel.textContent=t('Oktave ','Octave ')+p.octave
    for(const b of durations.children)press(b,b.dataset.graceDuration===duration.split('.')[0])
    for(const b of dots.children)press(b,Number(b.dataset.graceDots)===dotCount())
    const active=sequence.children[index]
    active.focus({preventScroll:true})
    active.scrollIntoView({block:'nearest',inline:'nearest'})
    if(sound&&p.midi>=0&&p.midi<=127)audition?.(p.midi)
  }
  async function save(change){
    if(form.inert||(!change.remove&&submit.disabled))return
    if(check){
      error.hidden=true
      form.inert=true
      try{await check(change)}
      catch(e){
        if(form.isConnected){
          error.hidden=false
          error.textContent=e.message
        }
        return
      }finally{form.inert=false}
      if(!form.isConnected)return
    }
    dismiss()
    apply(change)
  }
  form.onsubmit=e=>{
    e.preventDefault()
    return save({action:'grace',kind,notes})
  }
  form.onkeydown=e=>{
    if(e.altKey||e.isComposing)return
    const key=e.key.toLowerCase(),modifier=e.metaKey||e.ctrlKey
    if(modifier&&!['arrowup','arrowdown','enter'].includes(key))return
    if(/^[a-h]$/.test(key)){
      const pitch=nearest(key==='h'?'b':key,notes[index].pitch)
      if(e.shiftKey){if(!e.repeat)insert(pitch)}
      else setPitch(pitch)
    }else if(key==='arrowup'||key==='arrowdown')shift((key==='arrowup'?1:-1)*(modifier?12:1))
    else if(key==='arrowleft'||key==='arrowright')select(index+(key==='arrowleft'?-1:1))
    else if(key==='delete'||key==='backspace')erase()
    else if(key==='insert')insert()
    else if(['-','=','+'].includes(key))setAlter({'-':'f','=':'','+':'s'}[key])
    else if(key==='.')setDuration(null,(dotCount()+1)%3)
    else if(/^[1-7]$/.test(key))setDuration(values[7-Number(key)])
    else if(key==='enter'&&(modifier||sequence.contains(e.target)))form.requestSubmit()
    else return
    e.preventDefault()
    e.stopPropagation()
  }
  const voice=event.voiceCount?t(' · Stimme ',' · Voice ')+event.voice:''
  modal(t('Vorschläge · Takt ','Grace notes · Bar ')+event.bar+voice,[form],'graceDialog')
  draw()
}
