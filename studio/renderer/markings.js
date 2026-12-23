import {el,t,icon,modal,dismiss,imageURL} from './ui.js'
import {displayPitch} from './notation.js'
import {valueTicks} from './entry-grid.js'

const groups=[
  ['Artikulation','Articulation',[
    ['-.','Staccato'],['->','Akzent','Accent'],['--','Tenuto'],['-^','Marcato'],
    ['-!','Staccatissimo'],['-_','Portato'],['-+','Gestopft','Stopped'],['espressivo','Espressivo']
  ]],
  ['Fermaten','Fermatas',[
    ['veryshortfermata','Sehr kurz','Very short'],['shortfermata','Kurz','Short'],['fermata','Fermate','Fermata'],
    ['longfermata','Lang','Long'],['verylongfermata','Sehr lang','Very long'],
    ['henzeshortfermata','Henze kurz','Henze short'],['henzelongfermata','Henze lang','Henze long']
  ]],
  ['Verzierungen','Ornaments',[
    ['trill','Triller','Trill'],['mordent','Mordent'],['turn','Doppelschlag','Turn'],
    ['reverseturn','Umgekehrter Doppelschlag','Inverted turn'],['haydnturn','Haydn-Doppelschlag','Haydn turn'],
    ['slashturn','Durchstrichener Doppelschlag','Slashed turn'],['prall','Pralltriller','Prall'],
    ['prallprall','Doppelpraller','Double prall'],['prallmordent','Prallmordent','Prall mordent'],
    ['upprall','Praller von unten','Up prall'],['downprall','Praller von oben','Down prall'],
    ['upmordent','Mordent von unten','Up mordent'],['downmordent','Mordent von oben','Down mordent'],
    ['prallup','Praller aufwärts','Prall up'],['pralldown','Praller abwärts','Prall down'],['lineprall','Strichpraller','Line prall']
  ]],
  ['Spielweise','Technique',[
    ['upbow','Aufstrich','Up bow'],['downbow','Abstrich','Down bow'],['flageolet','Flageolett','Harmonic'],
    ['open','Offen','Open'],['halfopen','Halboffen','Half open'],['snappizzicato','Bartók-Pizzicato','Snap pizzicato'],
    ['thumb','Daumen','Thumb']
  ]],
  ['Zeichen','Symbols',[['segno','Segno'],['coda','Coda'],['varcoda','Coda-Variante','Alternate coda']]]
]

const syntax=name=>name.startsWith('-')?name:'\\'+name
const names=new Map(groups.flatMap(([, ,items])=>items.map(([name,de,en])=>[syntax(name),[de,en||de]])))
export const articulationName=value=>names.has(value)?t(...names.get(value)):value
export const articulationOptions=()=>[...names.keys()].map(value=>new Option(articulationName(value),value))
let previews

const normalized=text=>text.toLowerCase().normalize('NFD').replace(/\p{M}/gu,'')
const firstAvailable=list=>list.querySelector('button:not([hidden]):enabled')

// Each member of a repeated pair occupies half the passage. Both must fit
// a whole number of the chosen attacks, including for dotted durations.
function repetitions(event,division){
  return valueTicks(event.duration)*Number(division)/512
}
export function alternatingValues(event){
  if(!event?.duration)return []
  return ['8','16','32','64','128'].filter(value=>{
    const n=repetitions(event,value)
    return Number.isInteger(n)&&n>=1&&n<=128
  })
}

function pairProblem(first,last){
  if(!first?.pitches.length||!last?.pitches.length||first.bar!==last.bar||first.duration!==last.duration)
    return t('Wähle zwei gleich lange Noten oder Akkorde nebeneinander im selben Takt.',
      'Choose consecutive notes or chords of equal length in the same bar.')
  if(first.alternating?.index===0&&last.alternating?.index===1&&first.alternating.start===last.alternating.start)return
  if(first.alternating||last.alternating||first.tremolo||last.tremolo)
    return t('Entferne zuerst das vorhandene Tremolo.','Remove the existing tremolo first.')
  const tied=e=>e?.tied||e?.headMarks?.some(h=>h.tied)
  if(tied(first.prev)||tied(first)||tied(last))
    return t('Löse zuerst die Haltebögen des Notenpaars.','Remove the ties on these notes first.')
  if(first.tuplet||last.tuplet||first.grace||last.grace)
    return t('Wähle zwei Noten ohne Teilung oder Vorschläge.','Choose two notes without tuplets or graces.')
  if([first,last].some(e=>e.postMarks.some(m=>m?.kind==='arpeggio'||m?.kind==='laissezVibrer')))
    return t('Entferne zuerst Arpeggio oder Laissez vibrer.','Remove the arpeggio or laissez vibrer first.')
  // Interior members of a long manual beam have no bracket of their own.
  let prev=first.prev
  while(prev?.bar===first.bar&&!prev.beam)prev=prev.prev
  if(first.beam||last.beam||(prev?.bar===first.bar&&prev.beam==='['))
    return t('Stelle zuerst die automatische Balkensetzung wieder her.','Restore automatic beaming first.')
}

function alternatingChoices(events,add){
  const selected=events[0]
  if(events.length>2||!selected.pitches.length)return
  const first=selected.alternating?.index===1?selected.prev:selected
  const last=first?.next
  if(events.length===2&&(selected!==first||last!==events[1]))return
  const values=alternatingValues(first)
  const reason=pairProblem(first,last)||(!values.length&&t('Für diese Dauer gibt es keine passende Unterteilung.',
    'No subdivision fits this duration.'))
  if(events.length===2&&reason)return
  const title=t('Wechsel-Tremolo','Two-note tremolo')
  const terms=['Wechsel-Tremolo Wechseltremolo Zweiton-Tremolo','alternating tremolo two-note tremolo']
  const section=el('section','individualChoices alternatingChoices')
  const heading=el('div','alternatingHeading')
  heading.append(el('h3','label',title))
  section.append(heading)
  if(reason){
    const unavailable=add('alternating','','false',terms)
    unavailable.disabled=true
    unavailable.title=unavailable.textContent=reason
    heading.append(unavailable)
    return section
  }
  const partner=e=>e.pitches.map(displayPitch).join(' ')
  const pair=partner(first)+t(' und ',' and ')+partner(last)
  heading.append(el('small','',pair))
  const row=el('div','alternatingDivisions')
  row.setAttribute('role','group')
  row.setAttribute('aria-label',title+' · '+pair)
  for(const value of values){
    const active=first.alternating?.value===value
    const attacks=2*repetitions(first,value)+t(' Anschläge',' strokes')
    const label='1/'+value
    const button=add('alternating',value,String(active),[...terms,label,attacks])
    button.dataset.alternating=value
    button.setAttribute('aria-label',[title,label,attacks].join(' · '))
    if(first.alternating&&!active)button.title=t('Unterteilung ändern','Change subdivision')
    const text=el('span')
    text.append(el('strong','',label),el('small','',attacks))
    button.append(text)
    row.append(button)
  }
  section.append(row)
  return section
}

function individualChoices(event,add){
  const pitches=event.pitches.length
  const section=el('section','individualChoices')
  const group=el('div','playingChoices')
  const title=pitches?t('Spieltechnik und Atemzeichen','Technique and breath marks'):t('Nach der Pause','After the rest')
  group.setAttribute('role','group')
  group.setAttribute('aria-label',title)
  section.append(el('h3','label',title),group)
  function option(row,action,value,de,en,requires,aliases=''){
    const active=event.postMarks.some(m=>m?.kind===action&&m.value===value)
    const category=action==='breath'?'':'Spieltechnik technique'
    const token=action==='tremolo'?':'+value:syntax(value)
    const button=add(action,value,active?'true':'false',[category,action,token,de,en,aliases])
    const label=t(de,en)
    button.textContent=label
    button.setAttribute('aria-label',action==='tremolo'?'Tremolo '+label:label)
    if(!active&&requires){
      button.disabled=true
      button.title=requires
      button.setAttribute('aria-description',requires)
    }
    row.append(button)
  }
  if(pitches){
    option(group,'arpeggio','arpeggio','Arpeggio','Arpeggio',
      pitches<2&&t('Wähle einen Akkord mit mindestens zwei Tönen.','Select a chord with at least two pitches.'),'arp')
    option(group,'laissezVibrer','laissezVibrer','Laissez vibrer','Laissez vibrer',
      (event.tied||event.headMarks?.some(h=>h.tied))&&t('Entferne zuerst den Haltebogen.','Remove the outgoing tie first.'),
      'l.v. lv ausklingen lassen let ring')
    option(group,'glissando','glissando','Glissando','Glissando',
      (pitches!==1||event.next?.pitches.length!==1)&&t('Wähle die erste von zwei benachbarten Einzelnoten.','Select the first of two consecutive single notes.'))
  }
  const rest=event.fullRest&&t('Wähle eine Note, einen Akkord oder eine gewöhnliche Pause.','Select a note, chord or ordinary rest.')
  option(group,'breath','breathe','Atemzeichen','Breath mark',rest,'atemkomma komma comma')
  option(group,'breath','caesura','Zäsur','Caesura',rest,'zaesur')
  if(pitches){
    const row=el('div','tremoloChoices')
    row.setAttribute('role','group')
    const single=t('Einzel-Tremolo','Single-note tremolo')
    row.setAttribute('aria-label',single)
    row.append(el('h3','label',single))
    const base=parseInt(event.duration,10)
    const values=[8,16,32,64,128,256].filter(value=>value>base)
    // Keep an imported division outside the menu available for removal.
    const current=Number(event.postMarks.find(m=>m?.kind==='tremolo')?.value)
    if(current&&!values.includes(current))values.push(current)
    for(const value of values.sort((a,b)=>a-b)){
      const label='1/'+value
      option(row,'tremolo',String(value),label,label,false,'Einzel-Tremolo Einzeltremolo single-note tremolo')
    }
    section.append(row)
  }
  return section
}

export function chooseMarking(events,apply,articulationsOnly=false){
  const notes=events.filter(e=>e.pitches.length||events.length===1)
  const tools=el('div','markSearch')
  const search=el('input')
  search.type='search'
  search.placeholder=t('Zeichen suchen','Find a marking')
  search.setAttribute('aria-label',search.placeholder)
  const selection=notes.length===1
    ?notes[0].drums?.length?t('Schlagzeug','Drums'):notes[0].pitches.length>1?t('Akkord','Chord'):notes[0].pitches.length?t('Eine Note','One note'):t('Pause','Rest')
    :notes.length+t(' Noten',' notes')
  const count=el('small','',selection)
  count.setAttribute('role','status')
  tools.append(search,count)
  const list=el('div','markChoices')
  list.id='markingResults'
  search.setAttribute('aria-controls',list.id)
  const buttons=[],urls=[]
  const message=el('small')
  message.setAttribute('role','status')
  message.hidden=true
  function add(action,value,state,terms,img){
    const button=el('button')
    button.type='button'
    button.dataset.marking=action==='alternating'?'alternating-'+value:value
    button.dataset.action=action
    button.setAttribute('aria-pressed',state)
    button.title=state==='true'?t('Entfernen','Remove'):state==='mixed'?t('Ergänzen','Add where missing'):t('Einfügen','Insert')
    button.onclick=()=>{
      dismiss()
      // The range action toggles articulations by value. For a single
      // technique the empty value removes just that sign.
      apply(action!=='articulation'&&state==='true'?'':value,action)
    }
    buttons.push({button,img,value,keywords:normalized(terms.join(' '))})
    return button
  }
  if(!articulationsOnly){
    if(events.length===1&&!events[0].alternating)list.append(individualChoices(events[0],add))
    const alternating=alternatingChoices(events,add)
    if(alternating)list.append(alternating)
  }
  for(const [de,en,items] of groups){
    const section=el('section'),grid=el('div','symbolGrid')
    section.append(el('h3','label',t(de,en)),grid)
    for(const [name,label,enLabel] of items){
      const value=syntax(name)
      const n=notes.filter(e=>e.postMarks.some(m=>m?.kind==='articulation'&&m.value===value)).length
      const img=el('img')
      img.alt=''
      const button=add('articulation',value,n===0?'false':n===notes.length?'true':'mixed',[de,en,name,label,enLabel,value],img)
      button.append(img,el('span','',articulationName(value)))
      grid.append(button)
    }
    list.append(section)
  }
  search.oninput=()=>{
    const query=normalized(search.value.trim()).split(/\s+/)
    let matches=0
    for(const {button,keywords} of buttons){
      button.hidden=!query.every(word=>keywords.includes(word))
      if(!button.hidden)matches++
    }
    for(const row of list.querySelectorAll('section,.playingChoices,.tremoloChoices'))
      row.hidden=!row.querySelector('button:not([hidden])')
    const unavailable=matches&&!firstAvailable(list)
    message.hidden=matches>0&&!unavailable
    message.textContent=unavailable?list.querySelector('button:not([hidden])').title:
      matches?'':t('Kein passendes Zeichen','No matching markings')
    count.textContent=!search.value.trim()?selection:t(matches+' Treffer',matches+(matches===1?' result':' results'))
    list.scrollTop=0
  }
  search.onkeydown=e=>{
    if(e.isComposing)return
    if(e.key==='ArrowDown'||e.key==='Enter'){
      e.preventDefault()
      const item=firstAvailable(list)
      if(e.key==='ArrowDown')item?.focus()
      else if(search.value.trim())item?.click()
    }
  }
  const hint=el('small','',events.length===1?t('Erneut wählen zum Entfernen.','Choose again to remove.'):
    t('Erneut wählen zum Entfernen. Bei einer gemischten Auswahl werden fehlende Zeichen ergänzt.',
    'Choose again to remove. A mixed selection adds missing markings.'))
  modal(t('Spielzeichen','Markings'),[tools,list,message,hint],'markingPalette',()=>urls.forEach(url=>URL.revokeObjectURL(url)))
  search.focus()
  // Previews come from the engraver; the text choices work without them.
  previews??=window.studio.markingPreviews().catch(()=>{previews=null;return {}})
  previews.then(images=>{
    if(!list.isConnected)return
    for(const {img,value} of buttons){
      if(!img||!images[value])continue
      const url=imageURL(images[value])
      urls.push(url)
      img.src=url
    }
  })
}

export function chooseLines(events,apply){
  const notes=events.filter(event=>event.pitches.length)
  const choices=el('div','lineChoices')
  function option(operation,title,detail,symbol){
    const pedal=operation==='pedal'
    const hairpin=operation==='crescendo'||operation==='decrescendo'
    const span=pedal||hairpin?events:notes
    const start=span[0],last=span.at(-1)
    const end=hairpin?start?.hairpinEnd:start?.[operation+'End']
    const active=!!end&&end.bar===last.bar&&end.index===last.index&&(!hairpin||start.hairpinDirection===operation)
    const button=el('button')
    button.type='button'
    button.dataset.line=operation
    button.setAttribute('aria-pressed',String(active))
    button.disabled=span.length<2
    button.title=active?t('Entfernen','Remove'):t('Einfügen','Insert')
    const sign=el('span','lineSign')
    sign.setAttribute('aria-hidden','true')
    sign.append(pedal?'Ped.':operation==='trillSpan'?'tr':icon(symbol))
    const label=el('span','lineLabel')
    label.append(el('strong','',title),el('small','',detail))
    button.append(sign,label)
    button.onclick=()=>{dismiss();apply(operation)}
    choices.append(button)
  }
  option('slur',t('Legatobogen','Slur'),t('Töne gebunden spielen','Play the notes legato'),'slur')
  option('phraseSlur',t('Phrasierungsbogen','Phrasing slur'),t('Eine Phrase zusammenfassen','Group a musical phrase'),'slur')
  option('crescendo','Crescendo',t('Allmählich lauter','Gradually louder'),'cresc')
  option('decrescendo','Decrescendo',t('Allmählich leiser','Gradually softer'),'dim')
  const change=events[0]?.pedalStart||events.at(-1)?.pedalEnd
  option('pedal',t('Haltepedal','Sustain pedal'),change?t('Pedal am Einsatz wechseln','Change pedal at the shared beat'):
    t('Auch an Pausen ansetzen','Can start or end on rests'))
  option('trillSpan',t('Trillerlinie','Trill line'),t('Bis zur letzten Note trillern','Trill up to the last note'))
  const hint=el('small','',notes.length<2
    ?t('Gabeln und Pedal können auch an Pausen beginnen oder enden.','Hairpins and pedal lines can also start or end on rests.')
    :t('Wähle dieselbe Linie mit denselben Endpunkten erneut, um sie zu entfernen.','Choose the same line with the same endpoints to remove it.'))
  modal(t('Bögen und Linien','Slurs and lines'),[choices,hint],'linePalette')
  const current=choices.querySelector('button[aria-pressed="true"]:enabled')||firstAvailable(choices)
  current?.focus()
}

export function editStaffText(event,mark,apply){
  const field=el('input')
  field.id='staffText'
  field.value=mark?.value||''
  field.placeholder=t('z. B. dolce, pizz., mit Dämpfer','e.g. dolce, pizz., with mute')
  field.setAttribute('aria-label',t('Spielanweisung','Staff text'))
  field.maxLength=320
  const side=el('select')
  side.append(new Option(t('Über der Note','Above the note'),'up'),new Option(t('Unter der Note','Below the note'),'down'))
  side.value=mark?.direction||'up'
  side.setAttribute('aria-label',t('Platzierung','Placement'))
  const save=el('button','primary',mark?t('Ändern','Update'):t('Einfügen','Insert'))
  const cancel=el('button','',t('Abbrechen','Cancel'))
  cancel.onclick=dismiss
  const row=el('div','staffTextRow'),count=el('small')
  row.append(side,count,cancel,save)
  const valid=()=>{
    const n=Array.from(field.value).length
    count.textContent=n+' / 160'
    save.disabled=!field.value.trim()||n>160||/[\p{Cc}\p{Bidi_Control}\u2028\u2029\u200b\ufeff]/u.test(field.value)
  }
  field.oninput=valid
  valid()
  const form=el('form','staffEntry')
  form.append(field,row)
  save.type='submit'
  cancel.type='button'
  form.onsubmit=e=>{
    e.preventDefault()
    if(save.disabled)return
    const change={action:'text',value:field.value,direction:side.value}
    if(mark)change.markIndex=mark.markIndex
    dismiss()
    apply(change)
  }
  modal(t('Text · Takt ','Staff text · Bar ')+event.bar,[form],'textDialog')
  field.select()
}

export const beamable=e=>!!e.pitches.length&&parseInt(e.duration)>=8
export function chooseBeams(events,apply){
  const manual=events.some(e=>e.beam==='['||e.beam===']')
  const single=events.length===1,all=events.every(beamable),same=events[0].bar===events.at(-1).bar
  const choices=el('div','beamChoices')
  function option(operation,title,hint,enabled){
    const button=el('button')
    button.dataset.beam=operation
    button.append(el('strong','',title),el('small','',hint))
    button.disabled=!enabled
    button.onclick=()=>{dismiss();apply(operation)}
    choices.append(button)
  }
  option('beam',t('Verbinden','Join'),t('Mindestens zwei benachbarte Achtel oder kürzere Noten','Two or more adjacent eighth notes or shorter'),
    same&&!single&&all&&!events.some(e=>e.beam))
  option('noBeam',t('Trennen','Separate'),t('Kurze Noten einzeln mit Fähnchen setzen','Show individual flags on short notes'),
    same&&!manual&&events.some(e=>beamable(e)&&e.beam!=='off'))
  option('unbeam',t('Automatisch','Automatic'),t('Manuelle Gruppen und Trennungen entfernen','Remove manual groups and breaks'),
    same&&events.some(e=>e.beam))
  const hint=el('small','',same?t('Markiere bei bestehenden Balken die ganze Gruppe.','Select the whole group for existing beams.'):
    t('Wähle Noten innerhalb eines Takts.','Select notes in one measure.'))
  modal(t('Balken','Beams'),[choices,hint])
}
