import {eventID,phraseBetween,unpack} from './notation.js'
import {positionContext,sameBeat} from './selection-context.js'

const roles=new Set(['dynamic','fingering','articulation'])
const scopes=new Set(['score','staff','voice','bar','system'])
const pitchFilters=new Set(['exact','sound','name','all'])
const position=n=>Number.isSafeInteger(n)&&n>=0

// The engraving counts grace notes; the CLI counts only timed events. Validate
// the printed /m slot but key by parser address (one slot per fingered chord head).
function sourceKey(mark){
  if(!mark?.editable||!roles.has(mark.role)||!position(mark.markIndex))return
  const {event,markIndex,role,value}=mark
  if(!event?.stream||!event.bar||!position(event.index))return
  const slot=event.postMarks?.[markIndex]
  if(slot?.kind!==role||slot.value!==value||slot.head!==mark.headIndex)return
  if(mark.anchor?.a!==event.engraved+'/m'+markIndex)return
  return eventID(event)+'/m'+markIndex
}

function inScope(a,b,scope){
  if(scope==='score')return true
  if(scope==='system')return a.page===b.page&&Number.isFinite(a.box?.top)&&a.box.top===b.box?.top
  if(scope==='voice')return a.stream===b.stream&&(a.voice??1)===(b.voice??1)
  const sameStaff=a.staff?.id!=null&&b.staff?.id!=null?a.staff.id===b.staff.id:a.stream===b.stream
  return sameStaff&&(scope==='staff'||a.bar===b.bar)
}

// Geometry order differs between pages, voices, and chord-head directions.
// At one onset follow the staves from top to bottom, then source order.
function compare(a,b){
  const x=a.event,y=b.event
  return x.box.k-y.box.k||
    (sameBeat(x.onset,y.onset)?0:(x.onset??Infinity)-(y.onset??Infinity))||
    (x.staff?.id??Infinity)-(y.staff?.id??Infinity)||
    (x.voice??1)-(y.voice??1)||x.index-y.index||
    (a.markIndex??a.head??a.headIndex??0)-(b.markIndex??b.head??b.headIndex??0)
}

// A re-engraving can reuse every address with different music. Validate
// both operands against the live index before keeping even a single hit.
export function combineMatches(index,saved,current,mode){
  if(typeof index?.byID?.get!=='function'||!Array.isArray(saved)||!Array.isArray(current)||
      !['add','subtract','intersect'].includes(mode))return []
  let kind
  const first=new Map(),second=new Map()
  for(const [list,group] of [[saved,first],[current,second]]){
    for(const item of list){
      const {event,head}=item??{}
      if(!position(event?.box?.k)||index.byID.get(eventID(event))!==event)return []
      const role=head===undefined?item.role:printedRest(event)?'rest':'pitch'
      kind??=role
      if(!kind||kind!==role)return []
      let key
      if(role==='rest'){
        if(item.role!==undefined||item.markIndex!==undefined||head!==0||!printedRest(event))return []
        key=eventID(event)
      }else if(role==='pitch'){
        if(item.role!==undefined||item.markIndex!==undefined||!printedPitch(event,head))return []
        key=eventID(event)+'/h'+head
      }else key=sourceKey(item)
      if(!key)return []
      if(!group.has(key))group.set(key,item)
    }
  }
  if(mode==='add'){
    for(const [key,item] of second)if(!first.has(key))first.set(key,item)
  }else{
    const keepShared=mode==='intersect'
    for(const key of first.keys())if(second.has(key)!==keepShared)first.delete(key)
  }
  return [...first.values()].sort(compare)
}

export function similarMarks(index,mark,{scope='score',match='value'}={}){
  const origin=sourceKey(mark)
  if(!index?.marks||!origin||!scopes.has(scope)||!['value','kind'].includes(match))return []
  const result=new Map()
  for(const page of index.marks)for(const item of page){
    if(item.role!==mark.role||(match==='value'&&item.value!==mark.value))continue
    const key=sourceKey(item)
    if(!key||!inScope(mark.event,item.event,scope))continue
    if(!result.has(key)||item===mark)result.set(key,item)
  }
  // Keep the clicked segment. A stale selection cannot identify a group here.
  if(result.get(origin)!==mark)return []
  return [...result.values()].sort(compare)
}

// Navigation follows every selectable object, including read-only ink.
// Keep the exact clicked fragment so the caller can locate it by identity.
const volta=mark=>mark.role==='repeat'&&/\/e\d+$/.test(mark.anchor.a)
// Compare musical content, regardless of placement, glyph order and anchor ID.
// Marks never match just because both lack a /m slot (clefs, barlines, shared chord ties).
export function markingValue(mark){
  const {event,role}=mark
  if(role==='hairpin')return mark.operation
  if(role==='tie')return event.pitches[mark.headIndex??0]
  if(role==='clef')return event.clefChange?.value
  if(role==='barline')return event.barline?.value
  if(role==='keyChange')return event.keyChange&&[event.keyChange.key,event.keyChange.mode].join('/')
  if(role==='meterChange')return event.meter&&[event.meter.meter,event.meter.groups?.join('+')].join('/')
  if(role==='tempo'){
    const tempo=mark.atBeat?event.beatTempo:event.tempo
    return tempo&&JSON.stringify([tempo.unit,tempo.bpm,tempo.label])
  }
  if(['dynamic','fingering','articulation','harmony','text','grace','lyric','tremolo','alternating','rehearsal'].includes(role))
    return mark.value
}
export function relatedMarks(index,mark,{scope='score',exact=false}={}){
  if(!mark?.role||!mark.anchor?.a||!index?.marks||!index.byID||!scopes.has(scope))return []
  const result=new Map(),ending=volta(mark)
  const value=exact?markingValue(mark):undefined
  if(exact&&value==null)return []
  let found=false
  for(const page of index.marks)for(const item of page){
    if(item.role!==mark.role||!item.anchor?.a||volta(item)!==ending)continue
    if(item.role==='lyric'&&item.verse!==mark.verse)continue
    const {event,anchor,segments}=item
    if(!position(event?.box?.k)||index.byID.get(event.id)!==event)continue
    if(!inScope(mark.event,event,scope)||(exact&&markingValue(item)!==value))continue
    // Volta continuations have their own event on every system. Other
    // signatures can share one anchor ID across several staves.
    const key=ending?anchor.a:item.signature?event.id+'|'+anchor.a:segments??item
    if(item===mark)found=true
    if(!result.has(key)||item===mark)result.set(key,item)
  }
  return found?[...result.values()].sort(compare):[]
}

export function markTargets(marks,mixed=false){
  const seen=new Set(),targets=[]
  for(const mark of marks){
    const key=sourceKey(mark)
    if(mixed&&(!key||mark.role!==marks[0].role))return []
    if(!key||seen.has(key))continue
    seen.add(key)
    const {stream,bar,index}=mark.event
    targets.push({stream,bar,index,markIndex:mark.markIndex,...(mixed?{from:mark.value}:{})})
  }
  return targets
}

export function printedRest(event){
  const anchor=event?.heads?.[0]
  return event?.freeRest===true&&!event.visibilityLocked&&!event.drums&&!event.voiceLimited&&!event.tupletGraces&&
    event.pitches?.length===0&&event.heads?.length===1&&anchor?.role==='rest'&&anchor.a===event.engraved&&
    position(event.line)&&position(event.col)&&anchor.line===event.line&&anchor.col===event.col&&
    position(event.index)&&!!event.stream&&!!event.bar
}

export function similarRests(index,event,{scope='score',match='exact',beat=false,range}={}){
  if(!printedRest(event)||index?.byID?.get(event.id)!==event||!scopes.has(scope)||
    !['exact','full','all'].includes(match)||typeof beat!=='boolean')return []
  if(range!==undefined&&(!Array.isArray(range)||range.length!==2||
      !range.every(e=>e&&index.byID.get(e.id)===e)))return []
  const count=beat&&positionContext(event).beat
  if(beat&&!count)return []
  const matches=[]
  for(const candidate of range?phraseBetween(...range):index.ordered){
    if(!printedRest(candidate)||!inScope(event,candidate,scope))continue
    if(match==='exact'&&(event.duration!==candidate.duration||!!event.fullRest!==!!candidate.fullRest))continue
    if(match==='full'&&!candidate.fullRest)continue
    if(beat&&positionContext(candidate).beat!==count)continue
    matches.push({event:candidate,head:0})
  }
  return combineMatches(index,[],matches,'add')
}

function printedPitch(event,head){
  if(!position(head)||!position(event?.index)||!event.stream||!event.bar)return
  const pitch=event.pitches?.[head],anchor=event.heads?.[head]
  if(!pitch||anchor?.role!=='note_head'||anchor.a!==event.engraved+'/h'+head)return
  return pitch
}

function pitchValue(pitch,filter){
  if(filter==='sound')return unpack(pitch).midi
  if(filter==='name')return pitch.replace(/[',]+$/,'')
  if(filter==='all')return true
  return pitch
}

// Work on main noteheads, not grace glyphs or event-wide labels. A range
// is the editor's closed single-voice phrase, in either selection direction.
export function similarPitches(index,point,{scope='score',pitch='exact',duration=false,beat=false,chord=false,range}={}){
  const {event,head}=point??{}
  const origin=printedPitch(event,head)
  if(!origin||index?.byID?.get(event.id)!==event||!pitchFilters.has(pitch)||
      !scopes.has(scope)||![duration,beat,chord].every(v=>typeof v==='boolean'))return []
  if(range!==undefined&&(!Array.isArray(range)||range.length!==2||
      !range.every(e=>e&&index.byID.get(e.id)===e)))return []
  const events=range?phraseBetween(...range):index.ordered
  const value=pitchValue(origin,pitch)
  const count=beat&&positionContext(event).beat
  if(beat&&!count)return []
  const seen=new Set(),matches=[]
  for(const candidate of events){
    if(seen.has(candidate)||!inScope(event,candidate,scope)||!candidate.pitches.length)continue
    seen.add(candidate)
    if(chord&&candidate.pitches.length<2)continue
    if(duration&&event.duration!==candidate.duration)continue
    if(beat&&positionContext(candidate).beat!==count)continue
    for(let i=0;i<candidate.pitches.length;i++){
      const tone=printedPitch(candidate,i)
      if(tone&&pitchValue(tone,pitch)===value)matches.push({event:candidate,head:i})
    }
  }
  return matches.sort(compare)
}

export function pitchTargets(list){
  const targets=[],seen=new Set()
  for(const {event,head} of list){
    const pitch=printedPitch(event,head)
    if(!pitch)continue
    const {stream,bar,index}=event
    const key=eventID(event)+'/h'+head
    if(seen.has(key))continue
    seen.add(key)
    targets.push({stream,bar,index,head,pitch})
  }
  return targets
}
