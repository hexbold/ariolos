import {eventID} from './notation.js'

function upperBound(list,at,position){
  let low=0,high=list.length
  while(low<high){
    const mid=(low+high)>>>1
    if(position(list[mid])<=at)low=mid+1
    else high=mid
  }
  return low
}

function lookup(entries){
  // Source order can differ from score order. A reused definition may
  // legitimately point at several printed events. Never guess which one.
  entries.sort((a,b)=>a.start-b.start)
  let last
  for(const entry of entries){
    if(last&&entry.start<last.end)last.ambiguous=entry.ambiguous=true
    if(!last||entry.end>last.end)last=entry
  }
  return start=>{
    const entry=entries[upperBound(entries,start,e=>e.start)-1]
    if(entry&&start<entry.end)return entry
  }
}

// Only an actual engraved sign can be selected. A slur's closing token
// points back to its opening slot, even if another slur starts at that note.
function markResolver(index){
  const starts=new Map(),beamEnds=new Map()
  for(const page of index?.marks||[])for(const mark of page){
    if(mark.segments[0]!==mark)continue
    if(!starts.has(mark.event))starts.set(mark.event,[])
    starts.get(mark.event).push(mark)
    if(mark.role==='beam'&&mark.manual)beamEnds.set(mark.last,mark)
  }
  return (event,token)=>{
    const {role,from,edge,headIndex}=token
    if(edge==='end'&&role==='beam')return [beamEnds.get(event)].filter(Boolean)
    if(edge==='end'&&!from)return []
    const owner=from?index.byID.get(eventID({...from,stream:event.stream})):event
    return (starts.get(owner)||[]).filter(m=>m.role===role&&
      (role!=='beam'||m.manual)&&m.markIndex===(from?.markIndex??token.markIndex)&&
      (headIndex==null||headIndex===m.headIndex)&&(!from||!m.last||m.last===event))
  }
}

// The parser addresses the file in UTF-16. A textarea exposes each CRLF as
// one character. Count only the extra CRs preceding each requested offset.
export function sourcePositions(source,index){
  const cr=[]
  for(let i=source.indexOf('\r\n');i>=0;i=source.indexOf('\r\n',i+2))cr.push(i)
  const offset=i=>i-upperBound(cr,i-1,x=>x)
  const spanOf=({start,end})=>({start:offset(start),end:offset(end)})
  const entries=[],signs=[],byEvent=new Map(),byMark=new Map()
  const resolve=markResolver(index)
  // Index shared commands once per printed sign. An extracted part
  // can display a rehearsal or tempo command owned by another staff.
  function link(token,marks){
    if(!token||!marks.length)return
    const range=spanOf(token)
    signs.push({...range,candidates:[marks[0]]})
    for(const mark of marks)byMark.set(mark,range)
  }
  for(const page of index?.marks||[])for(const mark of page){
    if(mark.segments[0]!==mark)continue
    const {sourceSpan,beatTempo,lyrics,lyricIndex}=mark.event
    if(mark.role==='lyric'){
      const verse=lyrics?.verses.find(v=>v.verse===mark.verse)
      const word=sourceSpan?.lyrics?.find(s=>s.verse===mark.verse&&s.name===verse?.name&&s.slot===lyricIndex)
      if(!word||verse?.items[lyricIndex]?.value!==mark.value)continue
      // A hyphen or extender may have several printed fragments but
      // only one explicit token. Whitespace between tokens has no owner.
      for(const kind of ['word','hyphen','extender']){
        const pieces=mark.segments.filter(m=>(m.anchor.a.split('/')[1]||'word')===kind)
        link(word[kind],pieces)
      }
    }else if(mark.role==='tempo'){
      link(mark.atBeat?beatTempo?.sourceSpan??sourceSpan?.beatTempo:sourceSpan?.tempo,[mark])
    }else if(mark.role==='rehearsal'||mark.role==='clef'){
      link(sourceSpan?.[mark.role],[mark])
    }
  }
  for(const event of index?.ordered||[]){
    const span=event.sourceSpan
    if(!span)continue
    const entry={event,...spanOf(span),heads:span.heads.map(([start,end])=>spanOf({start,end}))}
    entries.push(entry)
    byEvent.set(event,entry)
    for(const token of span.marks||[]){
      // The dynamic takes precedence over its implicit hairpin release.
      if(token.implicit)continue
      const candidates=resolve(event,token),range=spanOf(token)
      signs.push({...range,candidates})
      if(token.edge!=='end')for(const mark of candidates)byMark.set(mark,range)
    }
  }
  const findEvent=lookup(entries),findSign=lookup(signs)
  return {
    selection(event,head,mark){
      const sign=byMark.get(mark)??byMark.get(mark?.segments[0])
      if(sign)return sign
      const entry=byEvent.get(event)
      if(!entry)return
      return (event.chord||entry.heads.length>1)&&entry.heads[head]||entry
    },
    target(start,end=start,preferred){
      const contains=range=>range.start<=start&&start<range.end&&end<=range.end
      const sign=findSign(start)
      if(sign&&contains(sign)){
        if(sign.ambiguous)return
        // A single ~ after a chord can denote several printed ties.
        const mark=sign.candidates.length===1?sign.candidates[0]:
          sign.candidates.find(m=>m===preferred?.segments[0])
        if(mark)return {event:mark.event,head:mark.headIndex??0,mark}
        return
      }
      const entry=findEvent(start)
      if(!entry||entry.ambiguous||!contains(entry))return
      const head=Math.max(0,entry.heads.findIndex(contains))
      return {event:entry.event,head}
    }
  }
}
