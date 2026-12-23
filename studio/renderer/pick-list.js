import {combineMatches,markTargets,pitchTargets,printedRest} from './similar.js'
import {eventID,phraseBetween,unpack} from './notation.js'

const replacements={
  fingering:/^[0-5]$/,
  dynamic:/^(?:p{1,5}|f{1,5}|mp|mf|fp|sf|sfz|sff|sfp|sp|spp|fz|rfz|n)$/,
  articulation:/^(?:-[.>^!_+-]|\\[a-z]+)$/
}

// A hit on a marking also carries its notehead for navigation. Never turn
// the wrapper into a pitch edit if the marking cannot be selected.
function picked(hit){
  if(hit?.mark!=null)return hit.mark.event===hit.event&&hit.mark.role?hit.mark:null
  if(hit?.role!==undefined||hit?.markIndex!==undefined)return hit
  return {event:hit?.event,head:hit?.head}
}

function checked(index,items,extra=[]){
  if(!Array.isArray(items)||items.some(item=>item?.mark!=null))return null
  const list=combineMatches(index,items,extra,'add')
  if(!list.length||list.some(item=>item.event.drums))return null
  if(!list[0].role&&printedRest(list[0].event)&&
      (list.length>512||list.some(({event})=>!validRest(event))))return null
  return list
}

function validRest(event){
  if(!printedRest(event)||event.id!==eventID(event)||
      event.engraved!==eventID({...event,index:event.engravingIndex??event.index}))return false
  if(event.voice===undefined)return !(event.voiceCount>1)
  return Number.isSafeInteger(event.voice)&&event.voice>=1&&event.voice<=4&&
    (event.voiceCount==null||event.voice<=event.voiceCount)
}

const restPick=event=>({event,head:0})

// A search result must be entirely valid. Never silently omit a stale,
// hidden or marked rest when preparing an operation on the whole group.
export function checkedRests(index,events){
  if(typeof index?.byID?.get!=='function'||!Array.isArray(events)||!events.every(validRest))return null
  return events.length?checked(index,events.map(restPick)):[]
}

// The live event identity has already been checked by combineMatches.
// Segments can have different geometry but the same source slot.
export function togglePick(index,items,item){
  const next=picked(item)
  const list=checked(index,items,[next])
  if(!list)return null
  const same=p=>p.event===next.event&&p.head===next.head&&p.markIndex===next.markIndex
  return items.some(same)?list.filter(p=>!same(p)):list
}

// Fill a run from the last clicked position, keeping disconnected picks
// on other staves. A pitch run includes whole chords and skips rests.
export function pickSpan(index,items,start,end){
  if(!start||!end||index?.byID?.get(start.id)!==start||index.byID.get(end.id)!==end)return null
  const phrase=phraseBetween(start,end)
  if(!phrase.length)return null
  const role=items?.[0]?.role
  if(!role&&validRest(items?.[0]?.event)){
    if(phrase.some(event=>index.byID.get(event.id)!==event))return null
    return checked(index,items,phrase.filter(validRest).map(restPick))
  }
  if(!role)return checked(index,items,phrase.flatMap(event=>event.pitches.map((_,head)=>({event,head}))))
  const events=new Set(phrase)
  const signs=index.marks.flatMap(page=>page.filter(m=>m.role===role&&m.editable&&events.has(m.event)))
  return checked(index,items,signs)
}

// Choose chord positions by sound, regardless of source order and
// stem direction. Equal pitches retain their distinct source head numbers.
export function filteredHeads(index,events,options={}){
  if(typeof index?.byID?.get!=='function'||!Array.isArray(events)||
      !options||typeof options!=='object'||Array.isArray(options))return null
  const {streams,voices,position='all',includeSingles=true}=options
  if(!['all','top','second','bottom','inner'].includes(position)||typeof includeSingles!=='boolean'||
      streams!==undefined&&(!Array.isArray(streams)||streams.some(s=>typeof s!=='string'||!s.trim()))||
      voices!==undefined&&(!Array.isArray(voices)||voices.some(v=>!Number.isSafeInteger(v)||v<1)))return null
  const selectedStreams=streams&&new Set(streams),selectedVoices=voices&&new Set(voices)
  const matches=[]
  for(const event of events){
    // Even a filtered-out rest must belong to this range's live revision.
    if(!event||index.byID.get(event.id)!==event||!Array.isArray(event.pitches))return null
    const {pitches}=event
    if(event.drums||!pitches.length||selectedStreams&&!selectedStreams.has(event.stream)||
        selectedVoices&&!selectedVoices.has(event.voice??1))continue
    if(pitches.length===1&&!includeSingles)continue
    let heads=[...pitches.keys()]
    if(pitches.length>1&&position!=='all'){
      const midi=pitches.map(p=>typeof p==='string'&&unpack(p)?.midi)
      if(!midi.every(Number.isFinite))return null
      heads.sort((a,b)=>midi[b]-midi[a]||a-b)
      if(position==='inner')heads=heads.slice(1,-1)
      else if(position==='second')heads=[heads[1]]
      else heads=[position==='top'?heads[0]:heads.at(-1)]
    }
    for(const head of heads)matches.push({event,head})
  }
  return matches.length?checked(index,matches):[]
}

export function pickChange(index,items,value){
  const list=checked(index,items)
  if(!list||typeof value!=='string')return null
  const {role,value:from}=list[0]
  if(!role){
    if(printedRest(list[0].event)){
      if(value!=='hide')return null
      return {action:'batchRestVisibility',visible:false,
        targets:list.map(({event:{stream,bar,index,voice=1}})=>({stream,bar,index,voice}))}
    }
    const targets=pitchTargets(list)
    if(replacements.articulation.test(value))return {action:'batchArticulation',targets,value}
    if(['sharps','flats'].includes(value))return {action:'batchPitches',targets,spelling:value}
    if(['1','-1','12','-12'].includes(value))return {action:'batchPitches',targets,semitones:Number(value)}
    return null
  }
  // The backend verifies the exact command and every replaced value.
  if(value&&!replacements[role].test(value))return null
  const mixed=list.some(mark=>mark.value!==from)
  if(!mixed&&value===from)return null
  return {action:'batchMarks',role,...(mixed?{}:{from}),value,targets:markTargets(list,mixed)}
}
