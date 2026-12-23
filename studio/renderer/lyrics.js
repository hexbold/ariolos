import {el,t,modal,dismiss} from './ui.js'
import {displayPitch,unpack} from './notation.js'
import {displayVerse,parseVerse,writtenVerse,useSyllableKey} from './lyric-entry.js'

function button(id,title,click){
  const b=el('button','',title)
  b.id=id
  b.type='button'
  b.onclick=click
  return b
}
const empty=()=>({value:''})
const pressed=(button,on)=>button.setAttribute('aria-pressed',String(!!on))
const pitchName=pitch=>{
  const label=displayPitch(pitch)
  return t(label.replace(/^B(♭?)/,(_,flat)=>flat?'B':'H'),label)
}
function compact(items){
  let n=items.length
  while(n&&!items[n-1].value)n--
  return items.slice(0,n)
}

// A local draft owns the whole verse. Switching between syllable entry and
// the line editor never writes intermediate words to the project.
export function chooseLyrics(event,mark,apply,audition){
  const {verses,notes}=event.lyrics
  const form=el('form','verseForm'),header=el('div','verseHeader'),mode=el('div','editModes')
  const verse=el('select'),line=el('textarea'),single=el('input')
  const count=el('span'),preview=el('div','lyricNotes'),feedback=el('div','lyricFeedback')
  const connectors=el('div','syllableRow'),controls=el('div','settingControls')
  const error=el('small','errorText'),hint=el('small')
  let pos=event.lyricIndex,items=[],original='',busy=false,confirm=false
  const n=()=>Number(verse.value)
  const exists=()=>n()<=verses.length
  let byNote=!!mark||pos>0
  verse.id='lyricVerse'
  verse.setAttribute('aria-label',t('Strophe','Verse'))
  for(const entry of verses)verse.add(new Option(t('Strophe ','Verse ')+entry.verse,entry.verse))
  if(verses.length<8)verse.add(new Option(verses.length?t('+ Neue Strophe','+ Add verse'):t('Strophe 1','Verse 1'),verses.length+1))
  verse.value=String(mark?.verse||1)
  const all=button('lyricLineMode',t('Ganze Strophe','Whole verse'),()=>switchMode(false))
  const one=button('lyricNoteMode',t('Silbe für Silbe','By syllable'),()=>switchMode(true))
  mode.append(all,one)
  header.append(verse,mode)
  line.id='lyricText'
  line.rows=3
  line.maxLength=32768
  line.placeholder=t('Gu-ten Mor-gen _ Welt!','Hel-lo _ world!')
  line.setAttribute('aria-label',t('Liedtext der Strophe','Verse lyrics'))
  single.id='lyricSyllable'
  single.type='text'
  single.placeholder=t('Silbe','Syllable')
  single.autocomplete='off'
  single.maxLength=160
  single.setAttribute('aria-label',t('Silbe der gewählten Note','Syllable for the selected note'))
  const prev=button('lyricPrev','←',()=>move(-1)),next=button('lyricNext','→',()=>move(1))
  prev.setAttribute('aria-label',t('Vorige Note','Previous note'))
  next.setAttribute('aria-label',t('Nächste Note','Next note'))
  const hyphen=button('lyricHyphen',t('Trennen','Hyphen'),()=>connect('hyphen'))
  const extender=button('lyricExtend',t('Verlängern','Extend'),()=>{
    if(items[pos]?.extender)connect('extender')
    else advance('_')
  })
  const skip=button('lyricSkip',t('Frei','Skip'),()=>{if(items[pos])items[pos]=empty();single.value='';move(1)})
  connectors.append(prev,single,next,hyphen,extender,skip)
  feedback.append(hint,count)
  preview.setAttribute('aria-label',t('Zuordnung zum Notentext','Syllables and notes'))
  error.setAttribute('role','alert')
  const cancel=button('lyricCancel',t('Abbrechen','Cancel'),dismiss)
  const save=el('button','primary',t('Übernehmen','Apply'))
  save.id='lyricApply'
  save.type='submit'
  const remove=button('lyricRemove','',()=>{
    if(!confirm){
      confirm=true
      remove.textContent=t('Löschen bestätigen','Confirm deletion')
      return
    }
    dismiss()
    apply({action:'lyrics',verse:n(),remove:true})
  })
  remove.className='danger'
  controls.append(remove,cancel,save)
  form.append(header,line,connectors,feedback,preview,error,controls)

  function clean(){
    confirm=false
    remove.textContent=t('Strophe löschen','Delete verse')
  }
  function valid(){
    error.textContent=''
    try{
      if(!byNote)items=line.value.trim()?parseVerse(line.value):[]
      if(items.length>notes.length){
        error.textContent=t('Zu viele Silben für diese Stimme. Anzahl singbarer Noten ','Too many syllables. Available notes ')+notes.length
        return false
      }
      const text=compact(items)
      if(!text.length)return false
      if(text.at(-1).hyphen){
        error.textContent=t('Nach dem Trennstrich fehlt eine Silbe.','Add the syllable after the hyphen.')
        return false
      }
      writtenVerse(text)
      return true
    }catch{
      error.textContent=t('Prüfe Trennstriche, Leerstellen und Sonderzeichen. Eine Silbe darf bis zu 80 Zeichen enthalten.',
        'Check hyphens, spaces and special characters. Each syllable can have up to 80 characters.')
      return false
    }
  }
  function draw(){
    clean()
    const ok=valid()
    const dirty=byNote?JSON.stringify(compact(items))!==original:line.value!==line.defaultValue
    verse.disabled=dirty
    remove.hidden=!exists()||dirty
    save.disabled=!ok||!dirty
    const total=notes.length
    count.textContent=items.filter(s=>s.value).length+t(' Silben · ',' syllables · ')+total+t(' Noten',' notes')
    pressed(all,!byNote)
    pressed(one,byNote)
    line.hidden=byNote
    connectors.hidden=!byNote
    hint.textContent=byNote?t('Leertaste weiter · Bindestrich trennt · _ verlängert','Space advances · Hyphen splits · _ extends')
      :t('Wörter mit Leerzeichen trennen. _ lässt eine Note frei, __ verlängert eine Silbe.',
        'Separate words with spaces. _ skips a note, __ extends a syllable.')
    prev.disabled=!pos
    next.disabled=pos+1>=total
    hyphen.disabled=!items[pos]?.value||next.disabled
    extender.disabled=!items[pos]?.value||(!items[pos]?.extender&&next.disabled&&!hasMelisma())
    pressed(hyphen,!!items[pos]?.hyphen)
    pressed(extender,!!items[pos]?.extender)
    preview.replaceChildren()
    const from=Math.min(Math.max(0,pos-3),Math.max(0,total-7))
    for(let i=from;i<Math.min(total,from+7);i++){
      const note=notes[i],s=items[i]
      const b=button('lyricSlot'+i,'',()=>jump(i))
      const label=t('T. ','M. ')+note.bar+' · '+pitchName(note.pitches[0])
      b.append(el('small','',label),el('strong','',(s?.value||'·')+(s?.hyphen?'–':s?.extender?'__':'')))
      b.title=label+' · '+(s?.value||t('Frei','Skip'))
      pressed(b,i===pos)
      preview.append(b)
    }
  }
  function choose(){
    single.value=items[pos]?.value||''
    draw()
    if(byNote){single.focus();single.select()}
    else line.focus()
  }
  function openVerse(){
    items=(verses[n()-1]?.items||[]).map(({value,hyphen,extender})=>({value,...(hyphen&&{hyphen}),...(extender&&{extender})}))
    original=JSON.stringify(compact(items))
    line.defaultValue=line.value=displayVerse(compact(items))
    pos=event.lyricIndex
    choose()
  }
  function hasMelisma(){
    const note=notes[pos]
    return !!(note?.slurEnd||note?.tied||note?.headMarks.some(h=>h.tied))
  }
  function advance(key){
    if(key==='_'&&hasMelisma()&&items[pos]?.value){
      items[pos]={value:items[pos].value,extender:true}
      move(1)
      return
    }
    while(items.length<notes.length)items.push(empty())
    const result=useSyllableKey(items,pos,key)
    if(key==='_'&&result.pos===pos&&result.items===items){
      error.textContent=t('Zum Verlängern brauchst du eine freie Folgenote.','An extender needs an empty following note.')
      return
    }
    items=result.items
    jump(result.pos)
  }
  function switchMode(value){
    if(value===byNote)return
    if(!byNote&&line.value.trim()&&!valid())return
    if(byNote){
      try{line.value=displayVerse(compact(items))}
      catch{valid();return}
    }
    byNote=value
    choose()
  }
  function jump(i){
    if(!byNote&&line.value.trim()&&!valid())return
    byNote=true
    pos=i
    choose()
    audition?.(unpack(notes[pos].pitches[0]).midi)
  }
  function move(delta){
    const dest=pos+delta
    if(dest>=0&&dest<notes.length)jump(dest)
    else choose()
  }
  function connect(key){
    if(!items[pos]?.value||pos+1>=notes.length)return
    const {value}=items[pos]
    items[pos]=items[pos][key]?{value}:{value,[key]:true}
    draw()
    single.focus()
  }
  verse.onchange=openVerse
  line.oninput=()=>{
    pos=0
    draw()
    if(!error.textContent&&items.length>7){pos=Math.min(notes.length,items.length)-1;draw()}
  }
  single.oninput=()=>{
    while(items.length<=pos)items.push(empty())
    items[pos]=single.value?{...items[pos],value:single.value}:empty()
    draw()
  }
  single.onkeydown=e=>{
    if(e.isComposing||e.metaKey||e.ctrlKey||e.altKey)return
    if(![' ','-','_'].includes(e.key))return
    e.preventDefault()
    advance(e.key)
  }
  form.onkeydown=e=>{
    if(!e.isComposing&&e.key==='Enter'&&(e.metaKey||e.ctrlKey)){e.preventDefault();form.requestSubmit()}
  }
  form.onsubmit=e=>{
    e.preventDefault()
    if(busy||!valid()||save.disabled)return
    busy=true
    const text=writtenVerse(compact(items))
    dismiss()
    apply({action:'lyrics',verse:n(),text})
  }
  modal(t('Liedtext','Lyrics')+' · '+event.stream,[form],'lyricsDialog')
  openVerse()
}
