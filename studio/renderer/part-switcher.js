import {$,el,t,icon,modal,dismiss,english} from './ui.js'
import {instrumentCatalog} from './instrument-catalog.js'
import {writtenIntervals,writtenInterval,writtenLabel} from './written.js'

let view

const scoreName=()=>t('Gesamtpartitur','Full score')
const fold=text=>text.toLowerCase().normalize('NFD').replace(/\p{M}/gu,'').replaceAll('ß','ss')
const partName=part=>part.name?.trim()||part.short_name?.trim()||part.streams[0]

function searchKey(part){
  // Keep the printed name. Use the other language only as a search alias.
  const name=fold(partName(part).replace(/\s+(?:\d+|[IVX]+)$/i,''))
  const entry=instrumentCatalog.find(item=>fold(item.name)===name||fold(item.de)===name)
  const words=[part.name,part.short_name,entry?.name,entry?.de,...part.streams].join(' ').toLowerCase()
  return fold(words+' '+words.replaceAll('ä','ae').replaceAll('ö','oe').replaceAll('ü','ue')).split(/[\s-]+/)
}

function pitchName(id){
  if(!id)return t('Klingend','Concert pitch')
  const name={
    bb:t('B-Klarinette','Bb clarinet'),a:t('A-Klarinette','A clarinet'),
    eb:t('Es-Altsaxofon','Eb alto sax'),f:t('Horn in F','Horn in F'),
    bb8:t('B-Tenorsaxofon','Bb tenor sax'),
    '8va':t('Eine Oktave höher','One octave higher'),
    '8vb':t('Eine Oktave tiefer','One octave lower')
  }[id]
  const n=writtenInterval(id).semitones
  return name+' ('+(n>0?'+':'−')+Math.abs(n)+')'
}

function pitchControl({active,current,written,solo}){
  const field=el('label','partPitch')
  const caption=el('span','',t('Stimmung','Pitch'))
  const name=partName(current)
  caption.append(el('small','',name))
  caption.title=name
  const select=el('select')
  select.id='writtenPitch'
  select.add(new Option(pitchName(''),''))
  const writtenGroup=el('optgroup')
  writtenGroup.label=t('Geschrieben · Halbtöne','Written · semitones')
  for(const id of Object.keys(writtenIntervals))writtenGroup.append(new Option(pitchName(id),id))
  select.append(writtenGroup)
  select.value=written
  select.onchange=()=>{
    const {choose}=view,id=select.value
    if(id===written||(id&&!writtenInterval(id)))return
    dismiss()
    choose(solo&&id?current.streams[0]:solo?'':active,id)
  }
  field.append(caption,select)
  return field
}

export function updatePartSwitcher({parts=[],active='',enabled,choose,written='',canWrite=false}){
  const button=$('partView')
  const solo=parts.length===1&&parts[0].staves===1&&!parts[0].percussion&&parts[0].streams?.length===1
  const current=solo?parts[0]:active&&parts.find(p=>p.streams?.[0]===active)
  canWrite=solo||!!current&&!current.percussion&&canWrite
  if(!canWrite||!writtenInterval(written))written=''
  if(button.getAttribute('aria-expanded')==='true'&&
     (!enabled||parts!==view.parts||active!==view.active||canWrite!==view.canWrite||written!==view.written))dismiss()
  view={parts,active,choose,current,canWrite,written,solo}
  const label=current?partName(current):scoreName()
  const title=(solo?t('Stimmung','Pitch'):t('Stimme wechseln','Switch part'))+' · '+label+(canWrite?' · '+pitchName(written):'')
  button.hidden=parts.length<=1&&!solo
  button.disabled=!enabled
  button.dataset.part=active
  if(canWrite)button.dataset.written=written
  else delete button.dataset.written
  button.title=title+'  '+(window.studio.mac?'⌘⇧P':'Ctrl+Shift+P')
  button.setAttribute('aria-label',title)
  button.setAttribute('aria-controls','modal')
  button.setAttribute('aria-expanded',String($('modal').open&&$('modal').classList.contains('partSwitcher')))
  button.replaceChildren(icon(current?'score':'ensemble'))
  if(!solo)button.append(el('span','partViewName',label))
  if(canWrite)button.append(el('span','partViewPitch',writtenLabel(written,!english)||t('Klingend','Concert')))
  button.append(icon('chevron'))
  button.onclick=showParts
}

export function showParts(){
  const button=$('partView'),dialog=$('modal')
  if(!view||button.hidden||button.disabled||dialog.open)return
  const {parts,active}=view
  const search=el('input'),field=el('label','partFilter')
  search.id='partSearch'
  search.type='search'
  search.autocomplete='off'
  search.spellcheck=false
  search.placeholder=t('Instrument suchen','Find an instrument')
  search.setAttribute('aria-label',search.placeholder)
  search.setAttribute('role','combobox')
  search.setAttribute('aria-autocomplete','list')
  search.setAttribute('aria-controls','partChoices')
  search.setAttribute('aria-expanded','true')
  field.append(icon('navigate'),search)
  const choices=el('div'),list=el('div')
  choices.id='partChoices'
  choices.setAttribute('role','listbox')
  choices.setAttribute('aria-labelledby','modalTitle')
  list.id='partList'
  list.setAttribute('role','presentation')
  const empty=el('p','partEmpty',t('Keine passende Stimme','No matching part'))
  empty.setAttribute('role','status')
  const hint=el('p','partHint')
  hint.append(icon('info'),t('Änderungen gelten auch in der Partitur.','Changes also apply to the full score.'))

  function option(id,label,number,staves){
    const row=el('button','partOption')
    row.id=number?'partOption'+number:'partFullScore'
    row.dataset.part=id
    row.tabIndex=-1
    row.setAttribute('role','option')
    row.setAttribute('aria-selected','false')
    row.title=label
    row.append(number?el('span','partOrdinal',String(number).padStart(2,'0')):icon('ensemble'),
      el('span','partLabel',label))
    if(staves>1)row.append(el('small','',staves+t(' Systeme',' staves')))
    if(active===id){
      row.setAttribute('aria-current','true')
      row.append(el('span','partCurrent',t('Aktuell','Current')))
    }
    row.onmousedown=e=>e.preventDefault()
    row.onclick=()=>{
      const {choose,written}=view
      dismiss()
      // Reconfirming the current part must keep its explicit written pitch.
      if(id!==active||!written)choose(id)
    }
    return row
  }
  const full=option('',scoreName())
  const rows=[]
  parts.forEach((part,i)=>{
    const id=part.streams?.[0]
    if(!id)return
    const row=option(id,partName(part),i+1,part.staves)
    rows.push({row,words:searchKey(part)})
    list.append(row)
  })
  choices.append(full,list)

  let visible,highlight
  function select(row){
    highlight?.setAttribute('aria-selected','false')
    highlight=row
    if(!row){search.removeAttribute('aria-activedescendant');return}
    row.setAttribute('aria-selected','true')
    search.setAttribute('aria-activedescendant',row.id)
    row.scrollIntoView({block:'nearest'})
  }
  search.oninput=()=>{
    const tokens=fold(search.value.trim()).split(/\s+/).filter(Boolean)
    visible=[full]
    for(const {row,words} of rows){
      row.hidden=!tokens.every(term=>words.some(word=>word.startsWith(term)))
      if(!row.hidden)visible.push(row)
    }
    empty.hidden=visible.length>1
    list.scrollTop=0
    select(tokens.length?visible[1]:visible.find(row=>row.dataset.part===active)||full)
  }
  search.onkeydown=e=>{
    if(e.isComposing||e.metaKey||e.ctrlKey||e.altKey||e.shiftKey)return
    const i=visible.indexOf(highlight),n=visible.length
    const next={ArrowDown:(i+1)%n,ArrowUp:i<=0?n-1:i-1,Home:0,End:n-1}[e.key]
    if(next!=null){e.preventDefault();select(visible[next])}
    if(e.key==='Enter'){e.preventDefault();highlight?.click()}
    if(e.key==='Escape'){e.preventDefault();dismiss()}
  }

  const outside=e=>{
    if(e.target!==dialog)return
    const r=dialog.getBoundingClientRect()
    if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)dismiss()
  }
  const content=view.solo?[]:[field,choices,empty]
  if(view.solo)hint.replaceChildren(icon('info'),t('Die Datei und die Wiedergabe bleiben klingend.','The file and playback keep concert pitch.'))
  if(view.canWrite)content.push(pitchControl(view))
  content.push(hint)
  modal(view.solo?t('Tonhöhe','Pitch'):t('Einzelstimmen','Parts'),content,'partSwitcher',()=>{
    button.setAttribute('aria-expanded','false')
    dialog.removeEventListener('click',outside)
    window.removeEventListener('resize',dismiss)
    dialog.style.removeProperty('left')
    dialog.style.removeProperty('top')
  })
  button.setAttribute('aria-expanded','true')
  if(view.solo)$('writtenPitch').focus({preventScroll:true})
  else{
    search.focus({preventScroll:true})
    search.oninput()
  }
  const anchor=button.getBoundingClientRect(),{width,height}=dialog.getBoundingClientRect()
  dialog.style.left=Math.max(10,Math.min(innerWidth-width-10,anchor.right-width))+'px'
  dialog.style.top=Math.max(10,anchor.top-height-8)+'px'
  dialog.addEventListener('click',outside)
  window.addEventListener('resize',dismiss)
}
