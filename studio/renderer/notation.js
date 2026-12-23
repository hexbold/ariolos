import {sameBeat} from './selection-context.js'
import {beamMarks} from './beams.js'
import {signatureMarks} from './signature-marks.js'
import {barlineMarks} from './barline-marks.js'

// Display and navigation use the native parser's event list. The engraving
// itself stays in an <img>. Only read numeric staff coordinates for mouse input.
const letters='cdefgab'
const topLine={treble:38,bass:26,alto:32,tenor:30,soprano:36,mezzosoprano:34,baritone:28,varbaritone:28,subbass:24,french:40}
const chromatic=[0,2,4,5,7,9,11]
function top(clef){
  const [,name,octave]=/^([a-z]+)([_^]8)?$/.exec(clef?.replaceAll('"',''))||[]
  return topLine[name]+(octave==='_8'?-7:octave==='^8'?7:0)
}
export function unpack(pitch){
  if(!pitch)return null
  const octave=3+(pitch.match(/'/g)?.length||0)-(pitch.match(/,/g)?.length||0)
  const step=pitch[0],alter=pitch.slice(1).replace(/[',]/g,'')
  const semitones=(alter.startsWith('f')?-1:1)*alter.length
  return {step,alter,octave,midi:(octave+1)*12+chromatic[letters.indexOf(step)]+semitones}
}
export function displayPitch(pitch){
  const p=unpack(pitch)
  return p?p.step.toUpperCase()+p.alter.replaceAll('s','♯').replaceAll('f','♭')+p.octave:''
}
function spell(step,octave,key){
  const fifths={c:0,d:2,e:4,f:-1,g:1,a:3,b:5}
  const n=key ? fifths[key.tonic.step]+key.tonic.alter*7-(key.mode==='minor'?3:0) : 0
  const alt=n>0&&'fcgdaeb'.slice(0,n).includes(step)?'s':n<0&&'beadgcf'.slice(0,-n).includes(step)?'f':''
  return step+alt+(octave>=3?"'".repeat(octave-3):','.repeat(3-octave))
}
export function letterPitch(step,event,reference,add){
  const ref=unpack(reference)
  const octave=ref?.octave??(top(event.clef)<30?3:4)
  const candidates=[octave-1,octave,octave+1].map(o=>spell(step,o,event.key))
  if(!ref)return candidates[1]
  if(add)return candidates.find(p=>unpack(p).midi>ref.midi)??candidates[2]
  return candidates.sort((a,b)=>Math.abs(unpack(a).midi-ref.midi)-Math.abs(unpack(b).midi-ref.midi))[0]
}
export const eventID=({stream,bar,index})=>'n:'+stream+'.'+bar+':'+index
export const sameVoice=(a,b)=>a.stream===b.stream&&(a.voice||1)===(b.voice||1)

// Keep the beat when switching voices. A sustained note may cover that beat
// without having an onset exactly there, so find its most recent start.
export function voiceAt(index,point,voice){
  const notes=index.byPage[point.page].filter(e=>e.stream===point.stream&&e.bar===point.bar&&(e.voice||1)===voice)
  return notes.findLast(e=>e.onset<=point.onset)||notes[0]
}

function staffLines(svg,summary){
  const height=Number(/viewBox="0 0 [\d.]+ ([\d.]+)"/.exec(svg)?.[1])
  const lines=new Map(), staff=new Map()
  if(!height)return lines
  let offset=0
  for(const part of summary.parts){
    for(const [stream,n] of Object.entries(part.stream_staves||{})){
      const key=offset+n-1
      if(!staff.has(key))staff.set(key,[])
      staff.get(key).push(stream)
    }
    offset+=part.staves
  }
  for(const section of svg.split('<g class="system"').slice(1)){
    const y=Number(/^[^>]*translate\([-\d.]+ ([-\d.]+)\)/.exec(section)?.[1])
    if(!Number.isFinite(y))continue
    // Silent measures have rest anchors but no playback columns.
    // A continuation slur still references a bar on the preceding system.
    const bars=new Set(Array.from(section.matchAll(/data-role="(?:note_head|rest)" data-a="n:[^".]+\.(\d+):/g),m=>m[1]))
    // A printed measure containing only spacers has no note or rest.
    for(const [,bar] of section.matchAll(/data-role="bar_line" data-a="m:(\d+)\/bar"/g))bars.add(bar)
    const paths=/<path d="M0 ([-\d.]+)L[^"]+" stroke-width="[\d.]+" data-role="staff_line" data-a="s:(\d+)"/g
    for(const [,bottom,id] of section.matchAll(paths)){
      const line={id:+id,y:(y+Number(bottom)-4)/height,space:1/height}
      for(const stream of staff.get(+id)||[])for(const bar of bars)lines.set(stream+'.'+bar,line)
    }
  }
  return lines
}

export function makeIndex({pages,summary},events){
  const byID=new Map(), byEngraving=new Map(), byPage=[], ordered=[]
  const pageByBar=new Map(),barCells=new Map(),unused=[]
  for(const [i,page] of pages.entries()){
    byPage[i]=[]
    const lines=staffLines(page.svg,summary)
    const boxes=new Map(page.measures.map(m=>[summary.barLabels?.[m.k],m]))
    // Whole-measure selection also covers staves with spacers that have
    // a printed staff but no editable pitch. Keep these out of the note index.
    for(const [id,staff] of lines){
      const [stream,bar]=id.split('.'),box=boxes.get(bar)
      if(box)barCells.set(id,{stream,bar,page:i,box,staff})
    }
    const anchors=new Map()
    unused.push(anchors)
    for(const a of page.anchors||[]){
      if(a.role==='note_head'||a.role==='rest')anchors.set(a.a,a)
    }
    for(const [bar,box] of boxes)pageByBar.set(bar,{i,box,anchors,lines})
  }
  const last=new Map()
  for(const e of events){
    const p=pageByBar.get(e.bar)
    if(!p)continue
    const id=eventID(e),engraved=eventID({...e,index:e.engravingIndex??e.index})
    const parts=e.drums??e.pitches
    const heads=parts.length?parts.map((_,i)=>p.anchors.get(engraved+'/h'+i)):[p.anchors.get(engraved)]
    if(heads.some(a=>!a||a.line!==e.line)||heads[0].col!==e.col){
      const cell=barCells.get(e.stream+'.'+e.bar)
      if(cell)cell.partial=true
      continue
    }
    const entry={...e,id,engraved,heads,page:p.i,box:p.box,staff:p.lines.get(e.stream+'.'+e.bar)}
    if(e.grace){
      entry.graceHeads=e.grace.notes.map((_,j)=>p.anchors.get(eventID({...e,
        index:e.engravingIndex-e.grace.notes.length+j})+'/h0'))
    }
    for(const head of heads)p.anchors.delete(head.a)
    for(const head of entry.graceHeads||[])if(head)p.anchors.delete(head.a)
    const channel=e.stream+'#'+(e.voice||1)
    const prev=last.get(channel)
    if(prev && !prev.gapAfter && (prev.bar===e.bar ? prev.index+1===e.index : +prev.bar+1===+e.bar && (e.voiceIndex??e.index)===0)){
      prev.next=entry
      entry.prev=prev
    }
    last.set(channel,entry)
    byPage[p.i].push(entry)
    byID.set(id,entry)
    byEngraving.set(engraved,entry)
    // A tuplet bracket can start before its first principal. Index only
    // this specific anchor, never the grace's own pitch or control marks.
    if(entry.tuplet&&(entry.tupletFromSpacer||(!entry.tuplet.index&&entry.grace))){
      const start=(e.engravingIndex??e.index)-entry.tuplet.index-(entry.grace?.notes.length??0)
      byEngraving.set(eventID({...e,index:start})+'/tuplet',entry)
    }
    ordered.push(entry)
  }
  // A partially editable cell may still contain some real notes. An
  // unmatched native head must not disappear from a batch transposition.
  for(const anchors of unused)for(const id of anchors.keys()){
    const cell=barCells.get(/^n:([^:]+):/.exec(id)?.[1])
    if(cell)cell.partial=true
  }
  const lyrics=new Map()
  for(const entry of ordered){
    if(!entry.lyrics?.slots)continue
    const {slots,verses}=entry.lyrics
    const notes=slots.map(slot=>byID.get(eventID({...slot,stream:entry.stream})))
    if(notes.some((note,i)=>!note||note.lyricIndex!==i)){delete entry.lyrics;continue}
    const data={notes,verses}
    for(const note of notes)note.lyrics=data
    for(const verse of verses)verse.items.forEach((item,i)=>{
      if(item.anchor&&notes[i])lyrics.set(item.anchor,{event:notes[i],verse:verse.verse,markIndex:i,value:item.value})
    })
  }
  const marks=indexMarks(pages,byID,byPage,byEngraving,lyrics)
  flagParallelDynamics(ordered)
  return {byID,byPage,ordered,barCells,pickup:events[0]?.pickup,marks}
}

// Don't offer to drop a dynamic over a different voice's level or hairpin.
// The CLI also checks spacers and unresolved marks without an interactive anchor.
function flagParallelDynamics(ordered){
  const cells=new Map()
  for(const event of ordered){
    if(!(event.voiceCount>1)||!Number.isFinite(event.onset))continue
    const key=event.stream+'.'+event.bar
    if(!cells.has(key))cells.set(key,[])
    cells.get(key).push(event)
  }
  for(const events of cells.values()){
    const points=events.sort((a,b)=>a.onset-b.onset),open=new Set()
    for(const event of points)if(event.inHairpin||event.hairpinArrival) {
      if((event.hairpinArrival||event.prev)?.bar!==event.bar)open.add(event.voice)
    }
    for(let i=0;i<points.length;){
      let j=i+1
      while(j<points.length&&sameBeat(points[i].onset,points[j].onset))j++
      const group=points.slice(i,j)
      for(const event of group){
        if(group.some(other=>other.voice!==event.voice&&(other.dynamic||other.hairpinBoundary))||
            [...open].some(voice=>voice!==event.voice))event.parallelDynamic=true
      }
      for(const event of group){
        if(event.hairpinArrival)open.delete(event.voice)
        if(event.hairpinEnd)open.add(event.voice)
      }
      i=j
    }
  }
}

export function hitTest(entries,x,y,width,height,input,preferred,hits){
  let best=null, distance=Infinity
  for(const event of entries){
    if(input&&event.voiceCount>1&&(event.voice!==(preferred?.voice||1)))continue
    const {box,staff:line}=event
    if(x<box.left-6/width||x>box.left+box.width+6/width)continue
    const topStep=top(event.clef)
    const staffInput=input&&!event.drums&&line&&Number.isFinite(topStep)
    for(const [head,a] of event.heads.entries()){
      const dx=(x-a.left-a.width/2)*width,dy=(y-a.top-a.height/2)*height
      let d=dx*dx+dy*dy
      let pitch,cy
      if(staffInput){
        const step=Math.round((y-line.y)*2/line.space)
        if(step < -5||step > 13||x<box.left||x>box.left+box.width)continue
        const n=topStep-step
        pitch=spell(letters[n%7],Math.floor(n/7),event.key)
        cy=line.y+step*.5*line.space
        // Choose the closest staff first, then the nearest rhythmic position.
        d=(step-4)**2*width**2+dx*dx+dy*dy*.001
      }else if(Math.abs(dx)>Math.max(9,a.width*width*.85)||Math.abs(dy)>Math.max(9,a.height*height*.8))continue
      if(hits)hits.push({event,head,distance:Math.sqrt(d)})
      if(d<distance||(d===distance&&preferred&&sameVoice(event,preferred))){best={event,head,pitch,cy};distance=d}
    }
  }
  return best
}

// A piano key is an absolute sounding pitch, even in a non-C key signature.
export function pianoPitch(midi,key){
  if(!Number.isInteger(midi)||midi<21||midi>108)throw new RangeError('Outside the piano keyboard.')
  return midiPitch(midi,key)
}

export function midiPitch(midi,key){
  if(!Number.isInteger(midi)||midi<12||midi>127)throw new RangeError('Outside the written pitch range.')
  const fifths={c:0,d:2,e:4,f:-1,g:1,a:3,b:5}
  const flats=key&&fifths[key.tonic.step]+key.tonic.alter*7-(key.mode==='minor'?3:0)<0
  const names=flats?'c df d ef e f gf g af a bf b':'c cs d ds e f fs g gs a as b'
  const o=Math.floor(midi/12)-4
  return names.split(' ')[midi%12]+(o<0?','.repeat(-o):"'".repeat(o))
}

export function phraseBetween(start,end){
  if(!start||!end||!sameVoice(start,end))return []
  if(start.box.k>end.box.k||(start.box.k===end.box.k&&start.index>end.index))[start,end]=[end,start]
  const notes=[]
  for(let n=start;n;n=n.next){
    notes.push(n)
    if(n===end)return notes
  }
  return []
}

// Hit-test slurs by their Bézier curve so a note under the arch stays selectable.
let curves=[new Map(),new Map()]
function readCurves(pages){
  // Pages without a change keep their curves from one of the last two scores.
  const next=new Map(pages.map(({svg})=>[svg,curves[0].get(svg)??curves[1].get(svg)??curveSamples(svg)]))
  curves=[next,curves[0]]
  return next
}
function curveSamples(svg){
  const paths=new Map()
  const size=/viewBox="0 0 ([\d.]+) ([\d.]+)"/.exec(svg)
  if(!size)return paths
  for(const section of svg.split('<g class="system"').slice(1)){
    const pos=/^[^>]*translate\(([-\d.]+) ([-\d.]+)\)/.exec(section)
    if(!pos)continue
    for(const [,d,back,id] of section.matchAll(/<path d="(M[-\d. ]+[CL][-\d. ]+)(L[-\d. ]+C[-\d. ]+Z)?[^"]*"[^>]*data-role="(?:tie|slur|glissando)" data-a="([^"]+)"/g)){
      const p=d.match(/-?[\d.]+/g).map(Number)
      if(![4,8].includes(p.length)||!p.every(Number.isFinite))continue
      // Closed slurs and ties have two cubic edges traversed in opposite
      // directions. Pick and highlight their center even at high zoom.
      if(back&&p.length===8){
        const inner=back.match(/-?[\d.]+/g)?.map(Number)
        if(inner?.length===8&&inner.every(Number.isFinite))for(let i=0;i<8;i+=2){
          p[i]=(p[i]+inner[6-i])/2
          p[i+1]=(p[i+1]+inner[7-i])/2
        }
      }
      const samples=[]
      const count=p.length===4?1:32
      for(let i=0;i<=count;i++){
        const t=i/count,s=1-t
        const point=j=>count===1?p[j+i*2]:s*s*s*p[j]+3*s*s*t*p[j+2]+3*s*t*t*p[j+4]+t*t*t*p[j+6]
        samples.push([(+pos[1]+point(0))/size[1],(+pos[2]+point(1))/size[2]])
      }
      if(!paths.has(id))paths.set(id,[])
      paths.get(id).push(samples)
    }
  }
  return paths
}

// The engraving groups many music symbols under the same drawing role.
// Only a matching source slot is authoritative for editing.
function markRole(role,kind){
  if(role==='beam'&&kind==='alternating')return 'alternating'
  if(role==='text'&&kind==='harmony')return 'harmony'
  if(role==='other')return ['tremolo','arpeggio','pedal'].includes(kind)?kind:null
  if(role==='articulation'&&['fingering','breath','trillSpan'].includes(kind))return kind
  if(role==='slur'&&kind==='phraseSlur')return kind
  if(role==='tie'&&kind==='laissezVibrer')return kind
  return ['tie','slur','hairpin','dynamic','articulation','tuplet','text','glissando'].includes(role)?role:null
}

function indexMarks(pages,byID,byPage,byEngraving,lyrics){
  // The engraver repeats the same source anchor once per visible system.
  // Group these fragments across pages, but keep their separate hit geometry.
  const groups=new Map(),drawn=readCurves(pages)
  return pages.map(({anchors,svg},page)=>{
    const shapes=drawn.get(svg),marks=[],used=new Map()
    const nextCurve=id=>{
      const n=used.get(id)??0
      used.set(id,n+1)
      return shapes.get(id)?.[n]
    }
    for(const a of anchors||[]){
      if(a.role==='lyric'){
        const key=a.a.split('/')[0],item=lyrics.get(key)
        if(!item||!/^l:\d+:\d+(?:\/(?:hyphen|extender))?$/.test(a.a))continue
        if(!groups.has(key))groups.set(key,[])
        const segments=groups.get(key)
        const m={...item,role:'lyric',page,anchor:a,editable:true,segments}
        segments.push(m)
        marks.push(m)
        continue
      }
      let event=byEngraving.get(a.a)??byEngraving.get(a.a.split('/')[0])
      if(!event)continue
      const suffix=/\/m(\d+)$/.exec(a.a)
      const markIndex=suffix?Number(suffix[1]):undefined
      const slot=event.postMarks?.[markIndex]
      const role=markRole(a.role,slot?.kind)
      if(!role)continue
      // An open/closed sign belongs to the drum head, not a separate
      // articulation. Only index marks with a writable token.
      if(event.drums&&(!['dynamic','articulation'].includes(role)||slot?.kind!==role))continue
      const single=['dynamic','articulation','text','harmony','fingering','alternating','tremolo','arpeggio','laissezVibrer','glissando','breath'].includes(role)
      // The vertical release stroke has its own source anchor. Both pieces
      // must select one pedal line and expose just two movable endpoints.
      const release=role==='pedal'&&slot?.value===')'
      if(release&&event.pedalStart)event=byID.get(eventID({...event.pedalStart,stream:event.stream}))
      if(!event)continue
      const tiedHead=role==='tie'?Number(/\/t(\d+)$/.exec(a.a)?.[1]):undefined
      // The engraver assigns /tN to a source head even when one ~ after
      // the duration creates every arc of the chord.
      const headIndex=event.headMarks?.[tiedHead]?.tied||
        (event.tied&&event.chord&&event.pitches[tiedHead])?tiedHead:slot?.head
      const end=event[role+'End']
      const last=end?byID.get(eventID({...end,stream:event.stream})):null
      const operation=role==='hairpin'?event.hairpinDirection:role
      const editable=single?slot?.kind===role:role==='tie'?event.tied||headIndex!=null:
        role==='tuplet'?event.tuplet?.index===0:!!(last&&operation)
      const group=role==='pedal'&&last?'pedal:'+event.id:a.a
      if(!groups.has(group))groups.set(group,[])
      const segments=groups.get(group)
      const curve=role==='laissezVibrer'?undefined:nextCurve(a.a)
      const mark={event,role,operation,last,anchor:a,page,editable,curve,markIndex,headIndex,
        value:slot?.value,direction:slot?.direction??event.markDirections?.[markIndex],segments}
      if(last&&!segments.length){
        // A dynamic at the end of a hairpin can be its implicit stop.
        if(role==='hairpin'){
          last.hairpinArrival=event
          for(const e of phraseBetween(event,last).slice(1,-1)){
            e.inHairpin=true
            e.hairpinSource=event
          }
        }
        event[role+'Boundary']=last[role+'Boundary']=true
      }
      if(role==='pedal'&&!release&&segments.at(-1)?.value===')')segments.splice(-1,0,mark)
      else segments.push(mark)
      marks.push(mark)
    }
    for(const event of byPage[page]){
      event.graceHeads?.forEach((anchor,markIndex)=>{
        if(!anchor)return
        const sign={event,role:'grace',editable:true,page,anchor,markIndex,
          value:event.grace.notes[markIndex].pitch}
        sign.segments=[sign]
        marks.push(sign)
      })
    }
    marks.push(...beamMarks(svg,byEngraving,page))
    marks.push(...signatureMarks(svg,byPage[page],page))
    marks.push(...barlineMarks(svg,byPage[page],page))
    return marks
  })
}

export function restoredMark(index,selected,original,change){
  if(!original||original.role==='beam'||!selected||!index||(change.value===''&&!change.automatic)||change.remove||['tie','headTie'].includes(change.action))return
  if(original.role==='lyric'&&change.verse!==original.verse)return
  // An automatic letter can change when moved across another mark.
  if(original.role==='rehearsal'&&change.action==='rehearsal'&&change.to)
    return index.marks[selected.page].find(m=>m.role==='rehearsal'&&m.event===selected&&m.editable&&
      (original.event.rehearsal.automatic?selected.rehearsal?.automatic:m.value===original.value))
  if(original.role==='fingering'&&change.to?.head!=null)
    return index.marks[selected.page].find(m=>m.editable&&m.role==='fingering'&&m.event===selected&&
      m.value===original.value&&m.headIndex===(selected.chord?change.to.head:undefined))
  const isSpan=!!original.last
  const candidates=index.marks.flat().filter(m=>m.segments[0]===m&&m.editable&&m.event===selected&&m.role===original.role&&
    (original.role==='lyric'?m.verse===original.verse:isSpan||(change.to?m.value===original.value:m.markIndex===original.markIndex)))
  return candidates.length===1?candidates[0]:undefined
}

function distanceToCurve(samples,x,y,w,h){
  let d=Infinity
  for(let i=1;i<samples.length;i++){
    const [u,v]=samples[i-1]
    const dx=(samples[i][0]-u)*w,dy=(samples[i][1]-v)*h
    const px=(x-u)*w,py=(y-v)*h
    const t=Math.max(0,Math.min(1,(px*dx+py*dy)/(dx*dx+dy*dy||1)))
    d=Math.min(d,Math.hypot(px-dx*t,py-dy*t))
  }
  return d
}

export function hitObject(index,page,x,y,w,h,input=false,preferred,hits){
  const note=hitTest(index.byPage[page]||[],x,y,w,h,input,preferred,hits)
  if(input)return note
  const head=note?.event.heads[note.head]
  let best=note,dist=head?Math.hypot((x-head.left-head.width/2)*w,(y-head.top-head.height/2)*h):Infinity
  for(const mark of index.marks[page]||[]){
    const a=mark.anchor,dx=(x-a.left-a.width/2)*w,dy=(y-a.top-a.height/2)*h
    const ex=Math.max(0,Math.abs(dx)-a.width*w/2),ey=Math.max(0,Math.abs(dy)-a.height*h/2)
    if(ex>5||ey>5)continue
    const d=mark.curve?distanceToCurve(mark.curve,x,y,w,h):Math.hypot(ex,ey)+Math.hypot(dx,dy)*.002
    if(hits&&d<=5)hits.push({event:mark.event,head:mark.headIndex??0,mark,distance:d})
    if(d<=5&&(d<dist||(preferred&&d===dist&&sameVoice(mark.event,preferred)))){best={event:mark.event,head:mark.headIndex??0,mark};dist=d}
  }
  return best
}

// Pick from the engraving: the other voice at this onset, the chord's other heads
// and signs on either end of a line. A line's printed segments share one action.
export function objectsFor(index,first,hits=[]){
  if(!first)return []
  const result=[],seen=new Set(),origin=first.event
  const append=({event,head,mark})=>{
    const key=mark?.signature?[event.id,mark.role,mark.anchor.a].join('|'):
      mark?(mark.segments||mark):event.heads[head]
    if(!key||seen.has(key))return
    seen.add(key)
    result.push(mark?{event,head,mark}:{event,head})
  }
  append(first)
  hits.sort((a,b)=>a.distance-b.distance).forEach(append)
  const events=[origin]
  if(origin.voiceCount>1&&Number.isFinite(origin.onset)){
    for(const e of index.byPage[origin.page])if(e!==origin&&e.stream===origin.stream&&
      e.bar===origin.bar&&sameBeat(e.onset,origin.onset)&&e.voice!==origin.voice)events.push(e)
  }
  const signatures=[]
  for(const event of events){
    for(const head of event.heads.keys())append({event,head})
    for(const mark of index.marks[event.page]){
      if(mark.signature){
        if(mark.event===event)signatures.push({event,head:0,mark})
        continue
      }
      const incoming=mark.role==='tie'&&event.prev===mark.event&&
        event.pitches.includes(mark.event.pitches[mark.headIndex??0])
      if(mark.event===event||mark.last===event||incoming)
        append({event:mark.event,head:mark.headIndex??0,mark})
    }
  }
  signatures.forEach(append)
  return result
}

export function objectsAt(index,page,x,y,w,h,preferred){
  const hits=[]
  const first=hitObject(index,page,x,y,w,h,false,preferred,hits)
  return objectsFor(index,first,hits)
}

// On a reduced page one screen pixel can cover two arcs. Disambiguate only
// strokes; nearby notes and attached marks stay in the full context menu.
export function ambiguousLines(first,hits){
  const mark=first?.mark
  const pedal=mark?.role==='pedal'&&mark.last
  if(!(pedal||mark?.curve)||!hits)return
  const nearest=hits.find(item=>item.mark===first.mark)
  if(!nearest||nearest.distance>2.5)return
  const choices=new Map([[first.mark.segments,first]])
  for(const item of hits){
    if(pedal){
      const other=item.mark
      if(other?.role==='pedal'&&other.last&&item.distance<=2.5&&
        (other.last===mark.event||other.event===mark.last))choices.set(other.segments,item)
      continue
    }
    // Mouse clicks can round down by nearly a CSS pixel. On opposite
    // sides of a stroke that changes the difference by up to two pixels.
    if(!item.mark?.curve||item.distance>2.5||item.distance>nearest.distance+2)continue
    if(!choices.has(item.mark.segments))choices.set(item.mark.segments,item)
  }
  if(choices.size>1)return [...choices.values()]
}

export function transposeByDrag(event,head,steps){
  if(!event.staff||!steps)return
  const p=unpack(event.pitches[head])
  if(!p)return
  const n=7*p.octave+letters.indexOf(p.step)+steps
  if(n<0||n>69)return
  return spell(letters[n%7],Math.floor(n/7),event.key)
}

export function movableMark(mark){
  if(mark.role==='rehearsal')return !!(mark.editable&&mark.signature&&mark.event?.rehearsal)
  return mark.editable&&!mark.signature&&(mark.headIndex==null||mark.role==='fingering')&&
    ['dynamic','articulation','text','harmony','fingering','slur','phraseSlur','trillSpan','pedal','hairpin'].includes(mark.role)
}

export function oppositeSide(mark){
  if(!mark?.editable||mark.event?.drums||!['fingering','articulation'].includes(mark.role))return
  if(mark.direction==='down')return 'up'
  if(mark.direction==='up')return 'down'
  // An automatic sign can be on either side. Read the rendered system
  // instead of guessing its position from clef, voice or stem rules.
  const y=mark.event.heads.map(a=>a.top+a.height/2)
  return mark.anchor.top+mark.anchor.height/2<(Math.min(...y)+Math.max(...y))/2?'down':'up'
}

export function fingerDestination(mark,event,head){
  if(!mark?.editable||mark.role!=='fingering'||!event?.pitches[head]||!sameVoice(event,mark.event)||
     (mark.event.chord&&mark.headIndex==null)||(mark.event===event&&head===(mark.headIndex??0))||
     !!event.voiceCount!==!!mark.event.voiceCount)return
  if(!event.chord&&event.postMarks.filter(m=>m?.kind==='fingering').length>1)return
  return {event,head,swap:!!(event.chord?event.headMarks[head].fingering:event.fingering)}
}

export function sharedTransition(mark){
  return mark?.role==='dynamic'&&mark.editable&&!!mark.event.hairpinArrival&&!!mark.event.hairpinEnd
}

export function acceptsMark(mark,event,edge='end'){
  if(!movableMark(mark)||mark.signature||mark.headIndex!=null||!event||!sameVoice(event,mark.event))return false
  if(mark.role==='harmony')return event!==mark.event&&!!mark.event.voiceCount===!!event.voiceCount&&
    !event.postMarks.some(m=>m?.kind==='harmony')
  if(mark.role==='text')return event!==mark.event&&!event.postMarks.some(m=>m?.kind==='text'&&m.value===mark.value)
  const restAllowed=!event.drums&&['dynamic','pedal','hairpin'].includes(mark.role)
  if(!(event.drums??event.pitches).length&&!restAllowed)return false
  if(!mark.last){
    if(event[mark.role]||event===mark.event)return false
    if(mark.role!=='dynamic')return true
    if(sharedTransition(mark)){
      const pivot=mark.event
      return (event.hairpinSource===pivot||event.hairpinSource===pivot.hairpinArrival)&&
        event.voice===pivot.voice&&!event.alternating&&!pivot.alternating&&
        !event.parallelDynamic&&!pivot.parallelDynamic
    }
    return !event.inHairpin&&!mark.event.inHairpin&&!event.parallelDynamic&&!mark.event.parallelDynamic&&
      mark.event.hairpinArrival!==event
  }
  const fromStart=edge==='start',fixed=fromStart?mark.last:mark.event,old=fromStart?mark.event:mark.last
  if(event===old||event===fixed)return false
  if(mark.role==='hairpin'&&(event.parallelDynamic||fixed.parallelDynamic))return false
  if(event[mark.role+'Boundary']){
    const arriving=mark.role==='hairpin'?event.hairpinArrival:mark.role==='pedal'?event.pedalStart:null
    const departing=mark.role==='hairpin'?event.hairpinEnd:mark.role==='pedal'?event.pedalEnd:null
    if(fromStart?(!arriving||departing):(!departing||arriving))return false
  }
  const span=phraseBetween(event,fixed)
  if(span.length<2||span[0]!==(fromStart?event:fixed))return false
  return !span.slice(1,-1).some(e=>(e!==old&&e[mark.role+'Boundary'])||
    (mark.role==='pedal'&&e.pedalStart&&e.pedalEnd)||
    (mark.role==='hairpin'&&(e.parallelDynamic||e.dynamic||(e.hairpinEnd&&e.hairpinArrival))))
}

export function dropTarget(mark,entries,x,y,width,height,edge='end'){
  // Project horizontal movement onto the mark's own staff, never another voice.
  // Allow the mouse to stay below the staff along the dynamics baseline.
  const hit=hitTest(entries,x,y,width,height,false,mark.event)
  if(hit)return acceptsMark(mark,hit.event,edge)?hit.event:null
  let best,distance=Infinity
  for(const event of entries){
    if(!sameVoice(event,mark.event))continue
    for(const a of event.heads){
      const dx=Math.abs((x-a.left-a.width/2)*width)
      const cy=event.staff?event.staff.y+2*event.staff.space:a.top+a.height/2
      const dy=Math.abs(y-cy)*height
      if(dx>Math.max(14,a.width*width*1.6)||dy>Math.max(45,(event.staff?.space||a.height)*height*10))continue
      const d=dx+dy*.06
      if(d<distance){distance=d;best=event}
    }
  }
  return acceptsMark(mark,best,edge)?best:null
}
