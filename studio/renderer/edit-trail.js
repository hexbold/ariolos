import {eventID,unpack} from './notation.js'
import {sameBeat} from './selection-context.js'
import {writtenInterval} from './written.js'
import {markingValue} from './similar.js'

// Use both sounding pitch and spelling. A written D on a B-flat
// clarinet is a concert C, even if its chord head has changed slots.
function toneAt(event,head,written){
  if(event.drums?.[head])return 'drum:'+event.drums[head]
  const p=unpack(event.pitches[head])
  if(!p)return event.heads[head]?'rest':null
  const interval=writtenInterval(written)
  const step=p.octave*7+'cdefgab'.indexOf(p.step)-(interval?.steps||0)
  return step+':'+(p.midi-(interval?.semitones||0))
}

// Slot numbers after a note can change when a preceding sign disappears.
// Match the edited item, including chord pitch, verse and the far endpoint
// of a line. Keep no references to native geometry or previous pages.
function signKey(item,written){
  if(!item||item.role==='repeat'||item.role==='beam')return
  const {event,role,verse,headIndex,last}=item
  const pitch=headIndex==null?null:toneAt(event,headIndex,written)
  const value=role==='tie'?null:role==='grace'?item.markIndex:markingValue(item)
  return JSON.stringify([role,verse,pitch,value,last?.bar,last?.onset])
}

// Adding a marking from a note can leave the note selected. The inserted
// sign is still a destination if its address is unambiguous.
export function editedMark(index,event,selected,change,head){
  if(selected?.event===event)return selected
  if(!change.value||!event||!index)return
  const role=change.action==='headFingering'?'fingering':change.action
  if(!['dynamic','articulation','harmony','fingering','text'].includes(role))return
  const matches=index.marks[event.page].filter(m=>m.segments[0]===m&&m.event===event&&m.role===role&&
    m.value===change.value&&(m.headIndex==null||m.headIndex===head))
  if(matches.length===1)return matches[0]
}

// Keep addresses only. The history must not retain a previous engraving, and
// revisiting a saved revision must not import edits from its abandoned branch.
export function editTrail(){
  const revisions=new Map()
  function record(before,after,point,head,{reset=false,written='',mark}={}){
    if(!after||after===before)return
    const list=reset?[]:revisions.get(before)||[]
    const {stream,bar,index,onset,voice=1}=point
    const tone=toneAt(point,head,written)
    const sign=mark?.event===point?signKey(mark,written):undefined
    const entry={stream,bar,index,onset,voice:voice||1,head,tone,sign}
    const other=p=>{
      if(p.stream!==stream||p.bar!==bar||p.voice!==entry.voice||!sameBeat(p.onset,onset))return true
      if(p.sign||sign)return p.sign!==sign
      return p.tone!==tone&&point.heads.some((_,i)=>toneAt(point,i,written)===p.tone)
    }
    revisions.delete(after)
    revisions.set(after,[entry,...list.filter(other)].slice(0,32))
    if(revisions.size>100)revisions.delete(revisions.keys().next().value)
  }
  function positions(hash,index,written=''){
    if(!index)return []
    const result=[],seen=new Set()
    let markings
    for(const entry of revisions.get(hash)||[]){
      const {stream,bar,onset,voice,tone}=entry
      const matches=e=>e&&e.stream===stream&&e.bar===bar&&
        (e.voice||1)===voice&&sameBeat(e.onset,onset)
      let event=index.byID.get(eventID(entry))
      if(!matches(event)){
        // Splitting an earlier rest moves event indices but not this beat.
        const cell=index.barCells?.get(stream+'.'+bar)
        if(!cell)continue
        const options=index.byPage[cell.page].filter(matches)
        if(options.length!==1)continue
        event=options[0]
      }
      if(entry.sign){
        if(!markings){
          markings=new Map()
          for(const page of index.marks)for(const item of page){
            if(item!==item.segments[0])continue
            if(!markings.has(item.event))markings.set(item.event,[])
            markings.get(item.event).push(item)
          }
        }
        const hits=markings.get(event)?.filter(m=>signKey(m,written)===entry.sign)
        if(hits?.length!==1||seen.has(hits[0]))continue
        const mark=hits[0]
        seen.add(mark)
        result.push({event,head:mark.headIndex??0,id:mark.anchor.a,mark})
        continue
      }
      let head=entry.head
      if(toneAt(event,head,written)!==tone){
        const heads=event.heads.map((_,i)=>i).filter(i=>toneAt(event,i,written)===tone)
        if(heads.length!==1)continue
        head=heads[0]
      }
      const id=event.heads[head]?.a
      if(!id||seen.has(id))continue
      seen.add(id)
      result.push({event,head,id})
    }
    return result
  }
  return {record,positions,clear:()=>revisions.clear()}
}
