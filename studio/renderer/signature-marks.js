export {bounds,outlines,include}

// Some measure-level marks have a stable semantic ID only in the engraving.
// Read the numeric bounds of native glyphs. No score markup enters the DOM.
function bounds(d){
  const coords=d.match(/-?\d+(?:\.\d+)?/g)
  if(!coords||coords.length%2)return
  let l=Infinity,r=-Infinity,t=Infinity,b=-Infinity
  for(let i=0;i<coords.length;i+=2){
    const x=+coords[i],y=+coords[i+1]
    l=Math.min(l,x);r=Math.max(r,x);t=Math.min(t,y);b=Math.max(b,y)
  }
  if([l,r,t,b].every(Number.isFinite))return {l,r,t,b}
}

function outlines(svg){
  const paths=new Map()
  for(const [,id,d] of svg.matchAll(/<path id="(\w+)" d="([MLCZ\d. -]+)"/g)){
    const box=bounds(d)
    if(box)paths.set(id,box)
  }
  return paths
}

function include(box,path,x,y,scale){
  if(!path||![x,y,scale].every(Number.isFinite)||scale<=0)return
  box.l=Math.min(box.l,x+scale*path.l)
  box.r=Math.max(box.r,x+scale*path.r)
  box.t=Math.min(box.t,y+scale*path.t)
  box.b=Math.max(box.b,y+scale*path.b)
}

// Section labels and automatic letters share one ID; a letter's frame is a separate
// unscaled path in system coordinates. Never derive the letter from the bar number.
function rehearsalBoxes(section,paths,candidates,boxes){
  if(!section.includes('data-role="rehearsal_mark"'))return
  const frames=new Map(),seen=new Set()
  const border=/<path d="([ML\d. -]+)" stroke-width="([\d.]+)" data-role="rehearsal_mark" data-a="(m:\d+\/mark)"\/>/g
  for(const [,d,stroke,id] of section.matchAll(border)){
    const box=bounds(d),p=Number(stroke)/2
    if(frames.has(id)||!box||!(p>0)){frames.set(id,null);continue}
    frames.set(id,{l:box.l-p,r:box.r+p,t:box.t-p,b:box.b+p})
  }
  const runs=/<g data-role="rehearsal_mark" data-a="(m:\d+\/mark)" aria-label="([^"]+)" transform="translate\(([-\d.]+) ([-\d.]+)\) scale\(([\d.]+)\)">((?:<use [^>]*\/>)+)<\/g>/g
  for(const [,id,raw,x,y,scale,run] of section.matchAll(runs)){
    const match=candidates?candidates.get(id):id
    if(!match)continue
    if(seen.has(id)){boxes.delete(match);continue}
    seen.add(id)
    const value=raw.replace(/&(amp|quot|apos|lt|gt);/g,(_,name)=>({amp:'&',quot:'"',apos:"'",lt:'<',gt:'>'})[name])
    const frame=frames.get(id)
    // Cropping a candidate engraving only needs ink bounds. Returning an
    // editable hit target also requires a matching event in the source.
    if(candidates){
      const {rehearsal,heads}=match.event,head=heads[0]
      if(!section.includes('data-role="'+head.role+'" data-a="'+head.a+'"'))continue
      if(rehearsal.automatic?!frame:frames.has(id)||rehearsal.value!==value)continue
    }
    const box={l:Infinity,r:-Infinity,t:Infinity,b:-Infinity,value}
    for(const [,path,dx,dy] of run.matchAll(/<use href="#(\w+)"(?: x="([-\d.]+)")?(?: y="([-\d.]+)")?\/>/g)){
      include(box,paths.get(path),Number(x)+scale*Number(dx||0),Number(y)+scale*Number(dy||0),+scale)
    }
    if(!(box.r>box.l&&box.b>box.t))continue
    if(frame)include(box,frame,0,0,1)
    boxes.set(match,box)
  }
}

function findBoxes(section,paths,resolve){
  const boxes=new Map()
  // Only process the flat <use> and single text-run groups that Ariolos
  // emits for these marks. Text itself need not be decoded.
  const tags=/<(?:use [^>]*data-role="(?:tempo|clef|key_signature|time_signature)"[^>]*\/>|g data-role="tempo"[^>]*>(?:<use [^>]*\/>)*<\/g>)/g
  for(const [tag] of section.matchAll(tags)){
    const id=/data-a="(m:\d+\/(?:tempo(?:\.\d+)?|time|(?:clef|key)@\d+(?:\.\d+)?))"/.exec(tag)?.[1]
    if(!id||(id.endsWith('/time')&&tag.includes('data-derived="1"')))continue
    const transform=/transform="translate\(([-\d.]+) ([-\d.]+)\) scale\(([\d.]+)\)"/.exec(tag)
    if(!transform&&tag.includes('transform='))continue
    const scale=transform?+transform[3]:1
    for(const [,path,x,y] of tag.matchAll(/<use href="#(\w+)"(?: x="([-\d.]+)")?(?: y="([-\d.]+)")?/g)){
      const top=Number(transform?.[2]||0)+scale*Number(y||0)
      const match=resolve(id,top)
      if(!match)continue
      if(!boxes.has(match))boxes.set(match,{l:Infinity,r:-Infinity,t:Infinity,b:-Infinity})
      include(boxes.get(match),paths.get(path),Number(transform?.[1]||0)+scale*Number(x||0),top,scale)
    }
  }
  return boxes
}

// Measure annotations can be pushed far above the staff by stacked text.
// The engraver exposes their glyphs in the SVG, outside the event list.
const extents=new WeakMap()
export function annotationBounds(page){
  if(extents.has(page))return extents.get(page)
  const {svg}=page,byBar=new Map()
  let paths
  for(const part of svg.split('<g class="system"').slice(1)){
    if(!/data-role="(?:tempo|rehearsal_mark)"/.test(part))continue
    const pos=/^[^>]*transform="translate\(([-\d.]+) ([-\d.]+)\)"/.exec(part)
    if(!pos)continue
    paths??=outlines(svg)
    const boxes=findBoxes(part,paths,id=>/\/tempo(?:\.\d+)?$/.test(id)?id:null)
    rehearsalBoxes(part,paths,null,boxes)
    for(const [id,box] of boxes){
      if(!(box.r>box.l&&box.b>box.t))continue
      const bar=id.slice(2,id.indexOf('/'))
      if(!byBar.has(bar))byBar.set(bar,{l:Infinity,r:-Infinity,t:Infinity,b:-Infinity})
      include(byBar.get(bar),box,+pos[1],+pos[2],1)
    }
  }
  extents.set(page,byBar)
  return byBar
}

export function signatureMarks(svg,events,page){
  const size=/viewBox="0 0 ([\d.]+) ([\d.]+)"/.exec(svg)
  if(!size||!(+size[1]>0&&+size[2]>0))return []
  const candidates=new Map(),inline=new Map(),meters=new Map()
  function add(id,event,role){
    // In a condensed score an ambiguous staff is left to the toolbar.
    const old=candidates.get(id)
    if(old&&old.event!==event&&(id.includes('/tempo.')||
        (old.event.stream!==event.stream&&(role==='clef'||role==='rehearsal')))){candidates.set(id,null);return}
    if(old===undefined)candidates.set(id,{id,event,role})
  }
  for(const e of events){
    const id='m:'+e.bar+'/'
    if(e.tempo?.explicit)add(id+'tempo',e,'tempo')
    if(e.beatTempo?.explicit&&e.beatTempo.anchor?.startsWith(id+'tempo.'))add(e.beatTempo.anchor,e,'tempo')
    const staff=e.staff?.id
    if(staff==null)continue
    if(staff===0&&e.index===0&&(e.rehearsal?.automatic||e.rehearsal?.value))add(id+'mark',e,'rehearsal')
    if(e.meter?.explicit){
      const time=id+'time'
      if(!meters.has(time))meters.set(time,new Map())
      const rows=meters.get(time)
      if(!rows.has(staff))rows.set(staff,{id:time,event:e,role:'meterChange'})
    }
    if(e.keyChange)add(id+'key@'+staff,e,'keyChange')
    if(!e.clefChange)continue
    const clef=id+'clef@'+staff
    if(e.clefChange.placement!=='inline'){add(clef,e,'clef');continue}
    if(e.prev?.clef===e.clef)continue
    if(!inline.has(clef))inline.set(clef,[])
    inline.get(clef).push(e)
  }
  // The engraver numbers inline clefs across the bar in onset order, so a
  // staff's suffixes can have gaps. Match its actual IDs; the ink is checked below.
  if(inline.size){
    const ids=new Map()
    for(const [,key,n] of svg.matchAll(/data-a="(m:\d+\/clef@\d+)\.(\d+)"/g)){
      if(!inline.has(key))continue
      if(!ids.has(key))ids.set(key,new Set())
      ids.get(key).add(n)
    }
    for(const [key,numbers] of ids){
      const events=inline.get(key).sort((a,b)=>a.index-b.index)
      let i=0
      for(const suffix of [...numbers].sort((a,b)=>+a-+b)){
        if(!events[i])break
        add(key+'.'+suffix,events[i++],'clef')
      }
    }
  }
  if(!candidates.size&&!meters.size)return []
  const paths=outlines(svg),marks=[]
  for(const part of svg.split('<g class="system"').slice(1)){
    const pos=/^[^>]*transform="translate\(([-\d.]+) ([-\d.]+)\)"/.exec(part)
    if(!pos)continue
    // m:N/time is shared by all digits and staves. Resolve each glyph to its
    // staff by absolute page position before merging numerator and denominator.
    function resolve(id,y){
      const rows=meters.get(id)
      if(!rows)return candidates.get(id)
      const at=(+pos[2]+y)/size[2]
      for(const row of rows.values()){
        const {y:top,space}=row.event.staff
        if(at>=top&&at<=top+4*space)return row
      }
    }
    const boxes=findBoxes(part,paths,resolve)
    rehearsalBoxes(part,paths,candidates,boxes)
    for(const [{id,event,role},{l,r,t,b,value}] of boxes){
      if(!(r>l&&b>t))continue
      const anchor={a:id,role,left:(+pos[1]+l)/size[1],top:(+pos[2]+t)/size[2],width:(r-l)/size[1],height:(b-t)/size[2]}
      const x=event.heads[0].left
      // An inline change must be between its preceding and following notes.
      if(role==='clef'&&(anchor.left>=x||(event.index&&(!event.prev||event.prev.bar!==event.bar||
          event.prev.heads[0].left>=anchor.left))))continue
      const removable=role==='tempo'||role==='rehearsal'||(role==='clef'?event.clefChange.removable:event.box.k!==0)
      const mark={event,role,operation:role,anchor,page,editable:true,removable,signature:true}
      if(role==='tempo'&&id===event.beatTempo?.anchor){
        mark.atBeat=true
        if(event.beatTempo.readOnly)mark.removable=mark.editable=false
      }
      if(role==='rehearsal')mark.value=value
      mark.segments=[mark]
      marks.push(mark)
    }
  }
  return marks
}
