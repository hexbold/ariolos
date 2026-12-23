import {el,t,icon,modal,dismiss} from './ui.js'
import {field} from './settings.js'
import {articulationName,articulationOptions} from './markings.js'
import {positionLabel} from './selection-menu.js'
import {positionContext} from './selection-context.js'
import {unpack} from './notation.js'
import {combineMatches,similarMarks,markTargets,similarPitches,pitchTargets,similarRests} from './similar.js'
import {pickChange} from './pick-list.js'
import {showPassagePreview} from './rebar-preview.js'

const label=node=>node.selectedOptions[0]?.text
function toggle(node,id,name){
  const box=el('input'),wrapper=el('label')
  if(id)box.id=id
  box.type='checkbox'
  wrapper.append(box,name)
  node.append(wrapper)
  return box
}

function partChoices(scope,summary){
  const group=el('optgroup')
  group.label='Instrument'
  for(const [i,p] of summary.parts.entries()){
    if(!p.streams?.length)continue
    group.append(new Option((i+1)+' · '+(p.name||p.streams[0]),'part:'+i))
  }
  if(group.children.length>1)scope.append(group)
}

function searchScope(value,summary){
  const part=value.startsWith('part:')?summary.parts[Number(value.slice(5))]:null
  return {
    scope:part||value==='range'?'score':value,
    accepts:event=>!event.drums&&(!part||part.streams.includes(event.stream))
  }
}

function toneChoices(match,index,pitchLabel){
  const group=el('optgroup'),pitches=new Set()
  group.label=t('Tonhöhe wählen','Choose a pitch')
  for(const e of index.ordered)if(!e.drums)for(const p of e.pitches)pitches.add(p)
  for(const pitch of [...pitches].sort((a,b)=>unpack(a).midi-unpack(b).midi||a.localeCompare(b)))
    group.append(new Option(pitchLabel(pitch),'pitch:'+pitch))
  if(pitches.size>1)match.append(group)
}

function articulationAction(value,targets){
  const events=new Set(targets.map(item=>item.event))
  let present=0
  for(const event of events)
    if(event.postMarks.some(m=>m?.kind==='articulation'&&m.value===value))present++
  const removing=present===events.size
  return (removing?present:events.size-present)+' × '+articulationName(value)+
    (removing?t(' entfernen',' · Remove'):t(' ergänzen',' · Add'))
}

function noteFilters({point,range,current,index,pitchLabel},scope,match,replace,form,display){
  const {event,head}=point,pitch=pitchLabel(event.pitches[head])
  const beat=positionContext(event,current.summary).beat
  const extra=el('div','pitchConditions')
  const duration=toggle(extra,'sameDuration',t('Notenwert','Duration')+' · 1/'+event.duration)
  const onset=toggle(extra,'sameBeat',t('Zählzeit ','Beat ')+beat)
  onset.disabled=!beat
  const chord=toggle(extra,'onlyChords',t('Nur Akkordtöne','Chords only'))
  form.append(extra)
  const title=positionLabel(event,current.summary)+' · '+pitch
  form.prepend(el('div','passageOrigin',title))
  if(range){
    scope.add(new Option(t('Markierte Passage','Selected passage'),'range'))
    scope.value='range'
  }
  for(const [key,de,en] of [['exact','Wie notiert','As written'],['sound','Klingend gleich','Same sounding pitch'],
    ['name','Alle Oktaven','All octaves'],['all','Beliebig','Any pitch']])match.add(new Option(t(de,en),key))
  toneChoices(match,index,pitchLabel)
  for(const [key,de,en] of [[1,'Halbton aufwärts','Semitone up'],[-1,'Halbton abwärts','Semitone down'],
    [12,'Oktave aufwärts','Octave up'],[-12,'Oktave abwärts','Octave down'],
    ['sharps','Mit Kreuzen schreiben','Respell with sharps'],['flats','Mit Be schreiben','Respell with flats']]){
    replace.add(new Option(t(de,en),String(key)))
  }
  const articulations=el('optgroup')
  articulations.label=t('Spielzeichen','Markings')
  for(const option of articulationOptions()){
    option.value='mark:'+option.value
    articulations.append(option)
  }
  replace.append(articulations)
  function filter(){
    const search=searchScope(scope.value,current.summary)
    const explicit=match.value.startsWith('pitch:')?match.value.slice(6):null
    display(similarPitches(index,point,{scope:search.scope,range:scope.value==='range'?range:undefined,
      pitch:explicit?'all':match.value,duration:duration.checked,beat:onset.checked,chord:chord.checked})
      .filter(({event,head})=>search.accepts(event)&&(!explicit||event.pitches[head]===explicit)))
  }
  scope.onchange=match.onchange=extra.onchange=filter
  filter()
  return targets=>{
    const heads=pitchTargets(targets)
    if(replace.value.startsWith('mark:')){
      const value=replace.value.slice(5)
      return {change:{action:'batchArticulation',targets:heads,value},description:articulationAction(value,targets)}
    }
    return {
      change:{action:'batchPitches',targets:heads,
        ...(+replace.value?{semitones:+replace.value}:{spelling:replace.value})},
      description:targets.length+t(targets.length===1?' Ton':' Töne',targets.length===1?' note':' notes')+' · '+label(replace)
    }
  }
}

export const restName=event=>event.fullRest?t('Ganztaktpause','Full bar rest'):'1/'+event.duration

function restFilters({point,range,current,index},scope,match,form,display){
  const {event}=point,beat=positionContext(event,current.summary).beat
  const extra=el('div','pitchConditions')
  const onset=toggle(extra,'sameBeat',t('Zählzeit ','Beat ')+beat)
  onset.disabled=!beat
  form.prepend(el('div','passageOrigin',positionLabel(event,current.summary)+' · '+restName(event)))
  form.append(extra,el('small','',t('Nur freie Pausen. Beim Ausblenden bleibt die Dauer erhalten.',
    'Only unmarked rests. Hiding them preserves their duration.')))
  if(range){
    scope.add(new Option(t('Markierte Passage','Selected passage'),'range'))
    scope.value='range'
  }
  match.add(new Option(t('Wie ausgewählt','As selected')+' · '+restName(event),'exact'))
  match.add(new Option(t('Alle Ganztaktpausen','All full bar rests'),'full'))
  match.add(new Option(t('Alle freien Pausen','All plain rests'),'all'))
  function filter(){
    const search=searchScope(scope.value,current.summary)
    display(similarRests(index,event,{scope:search.scope,range:scope.value==='range'?range:undefined,
      match:match.value,beat:onset.checked}).filter(item=>search.accepts(item.event)))
  }
  scope.onchange=match.onchange=onset.onchange=filter
  filter()
  return items=>({
    change:pickChange(index,items,'hide'),
    description:items.length+t(items.length===1?' Pause ausblenden':' Pausen ausblenden',
      items.length===1?' rest to hide':' rests to hide')
  })
}

const describeMark=(role,value)=>role==='articulation'?articulationName(value):value
function markFilters({index,mark,values,current},scope,match,replace,display){
  const describe=value=>describeMark(mark.role,value)
  for(const option of values)replace.add(new Option(option.text,option.value))
  replace.add(new Option(t('Entfernen','Remove'),''))
  let items=[]
  function update(){
    replace.value=match.value
    display(items.filter(m=>m.value===match.value))
  }
  function filter(){
    const preferred=match.value||mark.value
    const search=searchScope(scope.value,current.summary)
    items=similarMarks(index,mark,{scope:search.scope,match:'kind'}).filter(m=>search.accepts(m.event))
    match.replaceChildren(...Array.from(new Set(items.map(item=>item.value)),value=>new Option(describe(value),value)))
    if(items.some(m=>m.value===preferred))match.value=preferred
    update()
  }
  scope.onchange=filter
  match.onchange=update
  filter()
  return targets=>{
    const originals=[...new Set(targets.map(item=>item.value))]
    const mixed=originals.length>1
    const what=mixed?t('Zeichen','markings'):describe(originals[0])
    return {
      change:{action:'batchMarks',role:mark.role,...(mixed?{}:{from:originals[0]}),value:replace.value,targets:markTargets(targets,mixed)},
      description:targets.length+' × '+what+' → '+label(replace)
    }
  }
}

// Show one row per printed head or /m slot. Keep the selection across pages
// of results without building thousands of checkboxes in orchestral scores.
export function chooseSimilar(options){
  const {mark,current,name,pitchLabel,navigate,check,apply,errorText,rests}=options
  const form=el('form','settingsForm similarForm'),filters=el('fieldset')
  const scope=el('select'),match=el('select'),replace=el('select')
  const header=el('div','similarHeader'),count=el('span')
  const rows=el('div','similarRows'),feedback=el('div','errorText')
  const actions=el('div','settingControls')
  const close=el('button','',t('Abbrechen','Cancel')),preview=el('button','primary',t('Vorschau','Preview'))
  for(const [key,de,en] of [['score','Ganze Partitur','Full score'],['staff','Diese Notenzeile','This staff'],
    ['voice','Diese Stimme','This voice'],['bar','Hier im Takt','This bar on this staff']]){
    scope.add(new Option(t(de,en),key))
  }
  scope.add(new Option(t('Diese Systemzeile','This printed system'),'system'))
  partChoices(scope,current.summary)
  const all=toggle(header,'similarAll',count),pager=el('div','rebarNav'),position=el('span')
  const previous=el('button','', '‹'),next=el('button','', '›')
  previous.title=t('Vorige Treffer','Previous matches')
  next.title=t('Weitere Treffer','More matches')
  previous.type=next.type='button'
  pager.append(previous,position,next)
  header.append(pager)
  count.setAttribute('role','status')
  feedback.setAttribute('role','alert')
  filters.append(field('scope',t('Bereich','Scope'),scope),field('similarValue',name,match))
  close.type='button'
  close.onclick=dismiss
  preview.id='similarPreview'
  if(rests)preview.textContent=t('Ausblenden prüfen','Preview hiding rests')
  actions.append(close,preview)
  const title=options.picks?.length?t('Auswahl bearbeiten','Edit selection'):
    mark?t('Ähnliche Zeichen','Similar markings'):rests?t('Pausen auswählen','Select rests'):t('Noten auswählen','Select notes')
  const show=()=>modal(title,[form],'scoreSettings similarDialog')
  const pageSize=60
  let items=[],checked=new Set(),offset=0,pending=false
  const criteria=el('div','similarCriteria'),tools=el('div','similarCombine')
  const stageTitle=el('strong','similarTitle'),stageActions=el('div','settingControls')
  const replacement=field('replacement',mark?t('Ersetzen durch','Replace with'):t('Aktion','Action'),replace)
  function action(parent,id,text,cls=''){
    const button=el('button',cls,text)
    button.type='button'
    button.id='similar'+id
    parent.append(button)
    return button
  }
  const add=action(tools,'Add',t('+ Ergänzen','+ Add'))
  const subtract=action(tools,'Subtract',t('− Abziehen','− Subtract'))
  const reset=action(tools,'Reset',t('Neue Suche','New search'))
  const back=action(stageActions,'Back',t('Zurück','Back'))
  const confirm=action(stageActions,'Confirm','','primary')
  let search,combined=false
  const canPreview=()=>!pending&&!search&&checked.size&&(!rests||checked.size<=512)&&(!mark||Array.from(checked).some(item=>item.value!==replace.value))
  function refresh(){
    feedback.textContent=''
    all.checked=!!items.length&&checked.size===items.length
    all.disabled=!items.length
    all.indeterminate=!!checked.size&&!all.checked
    count.textContent=checked.size+t(' von ',' of ')+items.length+t(' ausgewählt',' selected')
    if(!mark)replacement.querySelector('label').textContent=checked.size&&replace.value.startsWith('mark:')
      ?articulationAction(replace.value.slice(5),Array.from(checked)):t('Aktion','Action')
    if(rests&&checked.size>512)feedback.textContent=t('Wähle höchstens 512 Pausen auf einmal.','Select at most 512 rests at once.')
    preview.disabled=!canPreview()
    add.disabled=subtract.disabled=confirm.disabled=!checked.size
  }
  function page(at){
    offset=at
    const end=Math.min(items.length,offset+pageSize)
    pager.hidden=items.length<=pageSize
    position.textContent=(offset+1)+'–'+end
    previous.disabled=!offset
    next.disabled=end===items.length
    rows.replaceChildren()
    for(const item of items.slice(offset,end)){
      const row=el('div','similarRow'),jump=el('button')
      const detail=positionLabel(item,current.summary)
      const pitch=item.event.pitches[item.head??item.headIndex??0]
      const where=(mark?describeMark(mark.role,item.value)+' · ':rests?restName(item.event)+' · ':'')+detail+(pitch?' · '+pitchLabel(pitch):'')
      const box=toggle(row,'',el('span','',where))
      box.checked=checked.has(item)
      box.onchange=()=>{
        if(box.checked)checked.add(item)
        else checked.delete(item)
        refresh()
      }
      jump.type='button'
      jump.title=t('Zur Stelle','Go to position')+' · '+where
      jump.setAttribute('aria-label',jump.title)
      jump.append(icon('arrow'))
      jump.onclick=()=>{dismiss();navigate(item)}
      row.append(jump)
      rows.append(row)
    }
    if(!items.length)rows.append(el('div','similarRow',search?.mode==='add'?
      t('Keine weiteren Treffer. Ändere die Suche.','No new matches. Adjust the filters.'):
      t('Keine passenden Stellen.','No matching positions.')))
    rows.scrollTop=0
    refresh()
  }
  function selected(){
    return items.filter(item=>checked.has(item))
  }
  function display(list){
    // During a second search list only items which would change the set.
    if(search?.mode==='add')list=combineMatches(options.index,list,search.base,'subtract')
    if(search?.mode==='subtract')list=combineMatches(options.index,search.base,list,'intersect')
    items=list
    checked=new Set(items)
    page(0)
  }
  function stage(){
    criteria.hidden=combined&&!search
    tools.hidden=actions.hidden=!!search
    replacement.hidden=!!search||!!rests
    reset.hidden=!combined
    stageTitle.hidden=stageActions.hidden=!search
    if(search){
      const size=search.base.length+t(' ausgewählt',' selected')
      const adding=search.mode==='add'
      stageTitle.textContent=(adding?t('Auswahl erweitern','Add to selection'):t('Von Auswahl abziehen','Subtract from selection'))+' · '+size
      confirm.textContent=adding?t('Hinzufügen','Add'):t('Abziehen','Subtract')
    }
  }
  function begin(mode){
    const base=selected()
    if(!base.length)return
    search={mode,base,items,checked,offset,scope:scope.value,match:match.value,replace:replace.value}
    search.flags=Array.from(criteria.querySelectorAll('input'),input=>input.checked)
    stage()
    scope.onchange()
    match.focus()
  }
  function finish(accept){
    const before=search
    const result=accept?combineMatches(options.index,before.base,selected(),before.mode):null
    search=null
    if(accept){
      combined=true
      items=result
      checked=new Set(items)
    }else{
      criteria.querySelectorAll('input').forEach((input,i)=>{input.checked=before.flags[i]})
      scope.value=before.scope
      scope.onchange()
      match.value=before.match
      items=before.items
      checked=before.checked
    }
    replace.value=before.replace
    stage()
    page(accept?0:before.offset)
    if(!checked.size)reset.focus()
    else if(rests)all.focus()
    else replace.focus()
  }
  add.onclick=()=>begin('add')
  subtract.onclick=()=>begin('subtract')
  back.onclick=()=>finish(false)
  confirm.onclick=()=>finish(true)
  reset.onclick=()=>{
    combined=false
    stage()
    scope.value=options.range?'range':'score'
    criteria.querySelectorAll('input').forEach(input=>{input.checked=false})
    if(!mark)match.value='exact'
    scope.onchange()
    if(mark){match.value=mark.value;match.onchange()}
    scope.focus()
  }
  form.addEventListener('keydown',e=>{
    if(search&&e.key==='Escape'){
      e.preventDefault()
      e.stopPropagation()
      finish(false)
    }
  })
  previous.onclick=()=>page(Math.max(0,offset-pageSize))
  next.onclick=()=>page(offset+pageSize)
  all.onchange=()=>{checked=new Set(all.checked?items:[]);page(offset)}
  replace.onchange=refresh
  criteria.append(filters)
  const read=rests?restFilters(options,scope,match,criteria,display):
    mark?markFilters(options,scope,match,replace,display):
    noteFilters(options,scope,match,replace,criteria,display)
  if(options.picks?.length){
    combined=true
    display(options.picks)
  }
  form.append(stageTitle,criteria,header,rows,tools,replacement,feedback,actions,stageActions)
  stage()
  form.onsubmit=async e=>{
    e.preventDefault()
    if(search){if(!confirm.disabled)finish(true);return}
    if(preview.disabled)return
    pending=preview.disabled=form.inert=true
    try{
      const {change,description}=read(selected())
      if(!change)throw new Error(t('Wähle die Stellen erneut.','Select the positions again.'))
      const candidate=await check(change)
      if(form.isConnected&&candidate)showPassagePreview({current:current.full??current,candidate,change,description,back:show,apply:()=>apply(change)})
    }catch(error){if(form.isConnected)feedback.textContent=errorText(error)}
    finally{pending=form.inert=false;preview.disabled=!canPreview()}
  }
  show()
}
