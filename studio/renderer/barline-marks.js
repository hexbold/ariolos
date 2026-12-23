import {bounds,outlines,include} from './signature-marks.js'

// A repeat can cross several systems. Its opening and closing strokes live
// on each staff. A volta bracket belongs to the first visible measure of
// that ending on this system, and its closing strokes to the last one.
function targets(section,heads){
  const lines=new Map(),voltas=new Map()
  function add(map,id,event,last=false){
    if(!map.has(id))map.set(id,new Map())
    const rows=map.get(id),staff=event.staff.id,old=rows.get(staff)
    if(old===null)return
    if(old&&old.event.stream!==event.stream){rows.set(staff,null);return}
    if(!old||(last?event.box.k>old.event.box.k:event.box.k<old.event.box.k))
      rows.set(staff,{id,event,l:Infinity,r:-Infinity,t:Infinity,b:-Infinity})
  }
  for(const [,head] of section.matchAll(/data-role="(?:note_head|rest)" data-a="(n:[^"]+)"/g)){
    const event=heads.get(head)
    if(!event)continue
    const {bar,barline,repeat,staff}=event
    if(['','||','|.'].includes(barline?.value))add(lines,'m:'+bar+'/bar',event)
    if(!Number.isSafeInteger(repeat?.number))continue
    const prefix='r:'+repeat.number+'/'
    if(bar===repeat.start)add(lines,prefix+'start',event)
    if(!repeat.endings?.length){
      if(bar!==repeat.end)continue
      add(lines,prefix+'end',event)
      if(staff.id===0&&repeat.count>2)add(voltas,prefix+'end',event)
      continue
    }
    const i=repeat.endings.findLastIndex(start=>+bar>=+start)
    if(i<0)continue
    const id=prefix+'e'+i
    if(staff.id===0)add(voltas,id,event)
    if(i+1<repeat.endings.length)add(lines,id+'/end',event,true)
  }
  return {lines,voltas}
}

function readSystem(section,heads,paths,dy,h){
  const {lines,voltas}=targets(section,heads),boxes=new Set()
  function staffAt(id,y,bottom){
    for(const box of lines.get(id)?.values()||[]){
      if(!box)continue
      const {y:top,space}=box.event.staff,start=top*h-dy,end=start+4*space*h
      // PianoStaff draws extra joins using exactly the same ID. Only
      // accept strokes spanning the five lines of this individual staff.
      if(bottom==null?y>start&&y<end:Math.abs(y-start)<.1&&Math.abs(bottom-end)<.1)return box
    }
  }
  const strokes=/<path d="([ML\d. -]+)" stroke-width="([\d.]+)" data-role="(bar_line|volta)" data-a="([^"]+)"\/>/g
  for(const [,d,width,role,id] of section.matchAll(strokes)){
    const path=bounds(d),p=+width/2
    if(!path||!(p>0)||!Number.isFinite(p))continue
    const line=role==='bar_line'
    const box=line?staffAt(id,path.t,path.b):voltas.get(id)?.get(0)
    if(!box)continue
    include(box,{l:path.l-p,r:path.r+p,t:path.t-(line?0:p),b:path.b+(line?0:p)},0,0,1)
    boxes.add(box)
  }
  if(!paths)return boxes
  // Repeat dots share the adjacent strokes' ID. The ending numerals use
  // scaled glyphs. Neither creates a target without the matching path.
  const dots=/<use href="#(\w+)" x="([-\d.]+)" y="([-\d.]+)" data-role="bar_line" data-a="(r:[^"]+)"\/>/g
  for(const [,glyph,x,y,id] of section.matchAll(dots)){
    const box=staffAt(id,+y)
    if(box)include(box,paths.get(glyph),+x,+y,1)
  }
  const digits=/<use href="#(\w+)" transform="translate\(([-\d.]+) ([-\d.]+)\) scale\(([\d.]+)\)" data-role="volta" data-a="(r:\d+\/e\d+)"\/>/g
  for(const [,glyph,x,y,scale,id] of section.matchAll(digits)){
    const box=voltas.get(id)?.get(0)
    if(box)include(box,paths.get(glyph),+x,+y,+scale)
  }
  // A printed count such as 3× has the same ID as the final repeat
  // stroke but a separate hit area above the top staff.
  const counts=/<g data-role="volta" data-a="(r:\d+\/end)" aria-label="(\d+)×" transform="translate\(([-\d.]+) ([-\d.]+)\) scale\(([\d.]+)\)">((?:<use [^>]*\/>)+)<\/g>/g
  for(const [,id,n,x,y,scale,run] of section.matchAll(counts)){
    const box=voltas.get(id)?.get(0)
    if(box?.event.repeat.count!==+n)continue
    for(const [,glyph,u,v] of run.matchAll(/<use href="#(\w+)"(?: x="([-\d.]+)")?(?: y="([-\d.]+)")?\/>/g)){
      include(box,paths.get(glyph),+x+scale*Number(u||0),+y+scale*Number(v||0),+scale)
    }
    boxes.add(box)
  }
  return boxes
}

export function barlineMarks(svg,events,page){
  const size=/viewBox="0 0 ([\d.]+) ([\d.]+)"/.exec(svg)
  if(!size||!(+size[1]>0&&+size[2]>0))return []
  const heads=new Map(),seen=new Set(),marks=[]
  for(const e of events){
    if(!e.staff||!e.heads?.[0]||!(e.barline||e.repeat?.start))continue
    const key=e.stream+'.'+e.bar
    if(seen.has(key))continue
    seen.add(key)
    heads.set(e.heads[0].a,e)
  }
  if(!heads.size)return []
  const paths=svg.includes('data-a="r:')?outlines(svg):null
  for(const section of svg.split('<g class="system"').slice(1)){
    const pos=/^[^>]*transform="translate\(([-\d.]+) ([-\d.]+)\)"/.exec(section)
    if(!pos||![+pos[1],+pos[2]].every(Number.isFinite))continue
    for(const {id,event,l,r,t,b} of readSystem(section,heads,paths,+pos[2],+size[2])){
      if(!(r>l&&b>t))continue
      const role=id.startsWith('r:')?'repeat':'barline'
      const anchor={a:id,role,left:(+pos[1]+l)/size[1],top:(+pos[2]+t)/size[2],width:(r-l)/size[1],height:(b-t)/size[2]}
      const removable=role==='repeat'||event.barline.value!==''
      const mark={event,role,operation:role,anchor,page,editable:true,removable,signature:true}
      mark.segments=[mark]
      marks.push(mark)
    }
  }
  return marks
}
