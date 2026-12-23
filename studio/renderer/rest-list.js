import {el,t,modal,dismiss,icon} from './ui.js'
import {eventID} from './notation.js'
import {positionLabel} from './selection-menu.js'
import {printedRest} from './similar.js'

const limit=512
function checkbox(id){
  const input=el('input')
  input.type='checkbox'
  if(id)input.id=id
  return input
}

// A skip has an onset and a source position, but no printed rest to hit.
// Resolve it by musical address even in measures without visible events.
export function restList({hidden,point,summary,apply,review,errorText}){
  const body=el('div','restBody'),list=el('div','restList')
  const multiple=hidden.length>1&&!!review
  const canHide=printedRest(point)
  list.id='hiddenRests'
  const show=()=>modal(t('Sichtbarkeit von Pausen','Rest visibility'),[body],'restVisibility')
  const choose=(rest,visible)=>{dismiss();apply(rest,visible)}
  if(canHide){
    const button=el('button','choice')
    button.id='hideRest'
    button.append(icon('hideRest'),el('strong','',t('Auswahl ausblenden','Hide selected rest')),el('kbd','','V'))
    button.onclick=()=>choose(point,false)
    body.append(button)
  }
  body.append(el('small','',multiple?
    t('Pausen einzeln einblenden oder mehrere für die Vorschau auswählen. Die Dauer bleibt erhalten.',
      'Show a rest directly or select several to preview. Their duration stays the same.'):
    t('Die Dauer bleibt erhalten. Ausgeblendete Pausen fehlen im Druck und lassen sich hier wieder einblenden.',
      'The duration stays in place. Hidden rests are omitted from print and can be restored here.')))
  const rows=hidden.map(rest=>{
    const row=el('div','restRow'),button=el('button','choice')
    const staff=summary.parts.find(part=>part.streams.includes(rest.stream))
    const part=staff?.streams.length>1&&!staff.stream_staves?.[rest.stream]?' · '+rest.stream:''
    const position=positionLabel(rest,summary)+part
    const duration=el('strong','',rest.fullRest?t('Ganzer Takt','Full bar'):'1/'+rest.duration)
    const location=el('span','',position),action=t('Einblenden','Show')
    button.dataset.rest=eventID(rest)
    button.append(el('b','',action))
    button.onclick=()=>choose(rest,true)
    const check=checkbox()
    if(multiple){
      const label=el('label')
      check.value=eventID(rest)
      label.append(check,duration,location)
      button.setAttribute('aria-label',[action,duration.textContent,position].join(' · '))
      row.append(label)
    }else button.prepend(duration,location)
    row.append(button)
    list.append(row)
    return {rest,row,check,words:[duration.textContent,position,rest.stream,''].join(' ').toLowerCase()}
  })
  if(!rows.length){
    if(!canHide)body.append(el('p','',t('Keine freien Pausen ausgeblendet.','There are no hidden plain rests.')))
    return show()
  }
  const count=el('strong','restCount',t('Ausgeblendet','Hidden')+' · '+rows.length)
  if(!multiple){
    body.append(count,list)
    return show()
  }
  const header=el('div','restHeader'),label=el('label'),all=checkbox('restSelectAll'),caption=el('span')
  const search=el('input'),empty=el('p','',t('Keine Treffer','No matches'))
  if(rows.length>6){
    search.type='search'
    search.id='restSearch'
    search.placeholder=t('Takt, Stimme oder Instrument','Bar, voice or instrument')
    search.setAttribute('aria-label',search.placeholder)
    search.setAttribute('aria-controls',list.id)
    body.append(search)
  }
  all.setAttribute('aria-controls',list.id)
  label.append(all,caption)
  count.setAttribute('role','status')
  header.append(label,count)
  list.append(empty)
  const controls=el('div','restControls'),selected=el('strong'),clear=el('button','',t('Auswahl leeren','Clear selection'))
  const next=el('button','primary',t('Vorschau','Preview')),error=el('div','errorText'),hint=el('small')
  selected.id='restSelected'
  selected.setAttribute('role','status')
  clear.id='restClear'
  next.id='restReview'
  next.setAttribute('aria-describedby',selected.id)
  next.setAttribute('aria-keyshortcuts','Control+Enter Meta+Enter')
  next.title=next.textContent+' · '+(window.studio.mac?'⌘':'Ctrl+')+'Enter'
  error.setAttribute('role','alert')
  hint.textContent=t('Bis zu 512 Pausen auf einmal. Grenze die Suche ein oder wähle einzelne Pausen.',
    'Select up to 512 rests at once. Narrow your search or select individual rests.')
  controls.append(selected,clear,next)
  body.append(header,list,hint,error,controls)

  // Select all is local to the current results. The preview always receives
  // the complete checked set in score order, including filtered-out rows.
  let matches=rows
  const chosen=()=>rows.filter(r=>r.check.checked)
  function update(){
    const total=chosen().length,here=matches.filter(r=>r.check.checked).length
    const filtered=!!search.value.trim()
    caption.textContent=filtered?t('Alle Treffer','All matches'):t('Alle auswählen','Select all')
    count.textContent=filtered?t('Treffer','Matches')+' · '+matches.length+' / '+rows.length:
      t('Ausgeblendet','Hidden')+' · '+rows.length
    empty.hidden=matches.length>0
    all.checked=here>0&&here===matches.length
    all.indeterminate=here>0&&!all.checked
    const tooMany=total-here+matches.length>limit
    all.disabled=!matches.length||tooMany
    hint.hidden=!tooMany
    if(rows.length>limit)for(const {check} of rows)check.disabled=total>=limit&&!check.checked
    selected.textContent=total+t(' ausgewählt',' selected')+
      (total>here?' · '+(total-here)+t(' außerhalb der Suche',' outside search'):'')
    clear.disabled=!total
    next.disabled=!total||total>limit
    error.textContent=''
  }
  search.oninput=()=>{
    // Keep numbers with their field so "Bar 2" never matches Voice 2 or Bar 20.
    const query=search.value.toLowerCase().replace(/\s+/g,' ')
    const parts=query.match(/(?:takt|stimme|zählzeit|bar|voice|beat) \d+\b|\S+/g)||[]
    matches=rows.filter(({row,words})=>{
      row.hidden=!parts.every(term=>words.includes(term.includes(' ')?term+' ':term))
      return !row.hidden
    })
    list.scrollTop=0
    update()
  }
  list.onchange=update
  all.onchange=()=>{
    for(const {check} of matches)check.checked=all.checked
    update()
  }
  clear.onclick=()=>{
    for(const {check} of chosen())check.checked=false
    update()
    if(search.isConnected)search.focus()
    else all.focus()
  }
  body.onkeydown=e=>{
    if((e.metaKey||e.ctrlKey)&&e.key==='Enter'&&!e.isComposing){
      e.preventDefault()
      if(!e.repeat)next.click()
    }
  }
  next.onclick=async()=>{
    if(body.inert||next.disabled)return
    const top=list.scrollTop
    const active=()=>body.isConnected&&body.closest('dialog')?.open
    const back=()=>{
      show()
      list.scrollTop=top
      next.focus()
    }
    body.inert=true
    try{await review(chosen().map(r=>r.rest),back,active)}
    catch(e){if(active())error.textContent=errorText(e)}
    finally{body.inert=false}
  }
  update()
  show()
  if(search.isConnected)search.focus()
}
