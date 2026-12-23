import {$,el,t,modal,dismiss} from './ui.js'
import {parseHarmony,transposeHarmony} from './harmony.js'
import {listeningTools} from './harmony-audio.js'
import {valueTicks} from './entry-grid.js'
import {positionLabel} from './selection-menu.js'

// A chord symbol is anchored to a printed event, including a rest. Stay
// in the same written voice even when moving by whole measures.
function neighbor(from,side,bar=false){
  const step=p=>p?.[side]&&!!p.voiceCount===!!p[side].voiceCount?p[side]:null
  let dest=step(from)
  if(bar){
    while(dest?.bar===from.bar)dest=step(dest)
    if(side==='prev'&&dest)while(step(dest)?.bar===dest.bar)dest=step(dest)
  }
  return dest
}

function place(rect){
  const dialog=$('modal')
  if(!rect||!dialog.open)return
  const {offsetWidth:w,offsetHeight:h}=dialog
  let x=Math.min(innerWidth-w-12,Math.max(12,rect.x+rect.width/2-w/2))
  let y=rect.bottom+24+h<innerHeight?rect.bottom+24:rect.y-20-h
  if(y<10){
    if(rect.right+w+36<innerWidth)x=rect.right+24
    else if(rect.left>w+36)x=rect.left-w-24
    y=rect.y-h/2
  }
  dialog.style.setProperty('--chord-x',x+'px')
  dialog.style.setProperty('--chord-y',Math.max(10,Math.min(innerHeight-h-10,y))+'px')
}

const parts=new Set([1,2,4,8,16,32,64,128].flatMap(n=>[512/n,768/n,896/n]))
function splitPositions(event){
  if(!Number.isSafeInteger(event.onset)||event.voiceCount||event.tuplet||event.grace||event.tremolo||event.alternating||event.beam||
    event.headMarks.some(m=>m.tied||m.suffix||m.fingering)||event.postMarks.some(m=>m?.kind!=='harmony'))return []
  const length=event.durationTicks??valueTicks(event.duration)
  return [...parts].filter(n=>Number.isInteger(n)&&parts.has(length-n)).sort((a,b)=>a-b)
}
function fraction(n){
  let d=512
  while(n%2===0&&d>1){n/=2;d/=2}
  return n+'/'+d
}

export function harmonyDialog(first,summary,{show,save,errorText,listen,shift,backing,canDivide}){
  let current=first,last,closed=false,failed=false,sequence=Promise.resolve(),version=0,rect
  const values=new Map()
  const valueAt=e=>values.get(e.id)??e.postMarks.find(m=>m?.kind==='harmony')?.value??''
  const form=el('form','harmonyForm'),where=el('div','harmonyWhere')
  const field=el('input')
  field.id='harmonyInput'
  field.autocomplete='off'
  field.maxLength=64
  field.spellcheck=false
  field.placeholder='Cmaj7/E'
  field.setAttribute('aria-label',t('Akkordsymbol','Chord symbol'))
  const status=el('output','harmonyStatus')
  status.setAttribute('aria-live','polite')
  const button=(id,label,title,handler)=>{
    const b=el('button','',label)
    b.id='harmony'+id
    b.type='button'
    b.title=title
    b.setAttribute('aria-label',title)
    b.onclick=handler
    return b
  }
  const rewrite=value=>{
    if(value!=null)field.value=value
    field.focus()
    update()
  }
  const transpose=n=>rewrite(transposeHarmony(field.value,n,spelling.value==='b'))
  const lower=button('Lower','−',t('Halbton tiefer','Down a semitone'),()=>transpose(-1))
  const raise=button('Raise','+',t('Halbton höher','Up a semitone'),()=>transpose(1))
  const spelling=el('select')
  spelling.setAttribute('aria-label',t('Vorzeichen beim Transponieren','Accidentals when transposing'))
  spelling.append(new Option('♯','#'),new Option('♭','b'))
  const row=el('div','harmonyEntry')
  row.append(field,lower,raise,spelling)
  const shortcuts=el('div','harmonyShortcuts')
  const qualities=[]
  for(const [i,suffix] of ['m','7','maj7','m7','sus4','dim','add9'].entries()){
    const pick=button('Quality'+i,suffix,suffix,()=>{
      const chord=parseHarmony(field.value)
      if(chord?.root)rewrite(chord.root+(chord.quality===suffix?'':suffix)+(chord.bass?'/'+chord.bass:''))
    })
    qualities.push(pick)
    shortcuts.append(pick)
  }
  const foot=el('div','harmonyActions')
  const prev=button('Prev','←',t('Zurück · ⇧ Leertaste','Previous · Shift Space'),()=>advance('prev'))
  const next=button('Next','→',t('Weiter · Leertaste','Next · Space'),()=>advance('next'))
  const repeat=button('Repeat',t('Wiederholen','Repeat'),t('Letztes Symbol übernehmen','Reuse last symbol'),()=>rewrite(last))
  const confirm=button('Confirm',t('Setzen','Apply'),t('Speichern · Enter','Save · Enter'),()=>advance())
  confirm.className='primary'
  foot.append(prev,next,repeat,confirm)
  const hint=el('div','harmonyHint',t('Leertaste · weiter     ⇧ Leertaste · zurück     ⌘/Strg ← → · Takt','Space · next     ⇧ Space · back     ⌘/Ctrl ← → · bar'))
  const sound=listeningTools({button,field,listen,shift,backing,reposition:()=>place(rect)})
  const location=el('div','harmonyLocation'),offset=el('select'),warning=el('div','harmonySplit')
  let onsetDraft='',dividing=false
  offset.id='harmonyOffset'
  offset.setAttribute('aria-label',t('Einsatz des Akkordsymbols','Chord symbol onset'))
  offset.onchange=()=>{
    const later=+offset.value>0
    if(later&&!dividing){
      onsetDraft=field.value
      if(field.value===valueAt(current))field.value=''
    }else if(!later)field.value=onsetDraft
    dividing=later
    where.textContent=positionLabel({event:{...current,onset:current.onset+Number(offset.value)}},summary)
    update()
    field.focus()
    field.select()
    place(rect)
  }
  location.append(where,offset)
  form.append(location,row,shortcuts,status,sound.row,sound.diagram,warning,foot,hint)
  form.onsubmit=e=>{e.preventDefault();advance()}
  function update(){
    const chord=parseHarmony(field.value)
    sound.update(chord?.value)
    const invalid=!!field.value&&!chord
    status.classList.toggle('errorText',invalid)
    status.textContent=invalid?t('Prüfe das Symbol, z. B. Dm7 oder G7/B.','Check the symbol, e.g. Dm7 or G7/B.'):
      chord?.root?[t('Grundton ','Root ')+chord.root,chord.quality,chord.bass&&t('Bass ','Bass ')+chord.bass].filter(Boolean).join('  ·  '):
      chord?t('Ohne Akkord','No chord'):t('International · B = H, Bb = B','International · Bb, F#m7, G7/B')
    lower.disabled=raise.disabled=spelling.disabled=!chord?.root
    for(const b of qualities){
      b.disabled=!chord?.root
      b.setAttribute('aria-pressed',String(chord?.quality===b.textContent))
    }
    if(chord?.root&&sound.unvoiced())status.textContent=t('Symbol ohne eindeutigen Klang · nur Druck','Ambiguous voicing · print only')
    const clearing=!dividing&&!field.value&&!!valueAt(current)
    warning.hidden=!dividing
    hint.hidden=dividing
    if(dividing)warning.textContent=current.pitches.length
      ?t('Studio teilt den Notenwert und bindet beide Teile. Der Ton klingt durch.','Studio splits the duration and ties the notes. The sound continues.')
      :t('Studio teilt die Pause an dieser Stelle.','Studio divides the rest at this position.')
    confirm.textContent=dividing?t('Teilen und setzen','Split and apply'):clearing?t('Entfernen','Remove'):t('Setzen','Apply')
    confirm.setAttribute('aria-label',confirm.textContent+' · Enter')
    if(clearing)status.textContent=t('Nur dieses Akkordsymbol entfernen','Remove just this chord symbol')
    confirm.disabled=invalid||(dividing&&!chord)
    prev.disabled=dividing||!neighbor(current,'prev')||invalid
    next.disabled=dividing||!neighbor(current,'next')||invalid
    repeat.disabled=!last
    field.setAttribute('aria-invalid',String(invalid))
    if(!sound.diagram.hidden)place(rect)
  }
  function present(){
    const value=valueAt(current)
    dividing=false
    const positions=canDivide?splitPositions(current):[]
    offset.hidden=!positions.length
    offset.replaceChildren(new Option(t('Am Einsatz','Onset'),'0'),
      ...positions.map(n=>new Option('+ '+fraction(n),String(n))))
    where.textContent=positionLabel({event:current},summary)
    field.dataset.anchor=current.id
    field.value=value
    if(value)spelling.value=/^[A-G]b/.test(value)?'b':'#'
    update()
    field.focus()
    field.select()
  }

  // Ordinary symbol edits leave event addresses stable and can be queued.
  // A split changes the following addresses, so it always ends the dialog.
  function advance(side,bar=false){
    if(closed||failed||field.readOnly)return
    if(dividing&&(side||!field.value))return
    const split=dividing?Number(offset.value):0
    const dest=side?neighbor(current,side,bar):null
    if(side&&!dest)return
    const point=current,value=field.value?parseHarmony(field.value)?.value:''
    if(value==null){update();field.focus();return}
    const step=++version
    if(!split)values.set(point.id,value)
    if(value)last=value
    if(dest){
      current=dest
      present()
    }else{
      field.readOnly=true
      for(const b of form.querySelectorAll('button,select'))b.disabled=true
    }
    form.setAttribute('aria-busy','true')
    sequence=sequence.then(async()=>{
      if(failed)return
      const newId=await save(point.id,value,split)
      if(step!==version||closed)return
      rect=show(newId??current.id)
      if(!dest)dismiss()
      else place(rect)
      form.setAttribute('aria-busy','false')
    }).catch(error=>{
      failed=true
      if(closed)return
      current=point
      present()
      field.readOnly=true
      for(const b of form.querySelectorAll('button,select'))b.disabled=true
      status.classList.add('errorText')
      status.textContent=errorText(error)
      form.setAttribute('aria-busy','false')
    })
  }
  field.oninput=update
  field.onkeydown=e=>{
    if(e.isComposing)return
    if(e.altKey&&e.key===' '){e.preventDefault();if(!e.repeat)sound.play();return}
    const bar=(e.metaKey||e.ctrlKey)&&['ArrowLeft','ArrowRight'].includes(e.key)
    if(!bar&&e.key!==' '&&e.key!=='Enter')return
    e.preventDefault()
    if(!e.repeat)advance(bar?(e.key==='ArrowRight'?'next':'prev'):e.key===' '?e.shiftKey?'prev':'next':null,bar)
  }
  rect=show(current.id)
  const resize=()=>place(rect)
  modal(t('Akkordsymbol','Chord symbol'),[form],'harmonyDialog',()=>{
    closed=true
    window.removeEventListener('resize',resize)
    $('pages').focus({preventScroll:true})
  })
  window.addEventListener('resize',resize)
  present()
  resize()
}
