// The engraver labels the polygons of a group with its first event ID.
// Each vertical stem carries its own event ID. Read only their numeric
// geometry, in system-local staff spaces rounded to two decimal places.
const close=(a,b)=>Math.abs(a-b)<.025
const edge=(beam,x)=>beam.y1+(beam.y2-beam.y1)*(x-beam.left)/(beam.right-beam.left)

function polygon(points){
  const cells=points.split(/[ ,]/)
  if(cells.length!==8||cells.includes(''))return
  const p=cells.map(Number)
  if(!p.every(Number.isFinite))return
  const [left,y1,right,y2,x3,y3,x4,y4]=p,thickness=y4-y1
  if(right<=left||x3!==right||x4!==left||!thickness||!close(thickness,y3-y2))return
  return {left,right,y1,y2,thickness}
}

function stemsIn(section){
  const stems=new Map()
  for(const [,d,width,id] of section.matchAll(/<path d="M([-\d. ]+L[-\d. ]+)" stroke-width="([\d.]+)" data-role="stem" data-a="([^"]+)"\/>/g)){
    const cells=d.split(/[ L]/)
    const [x,base,x2,tip]=cells.map(Number)
    const valid=!stems.has(id)&&cells.length===4&&!cells.includes('')&&
      [x,base,x2,tip,+width].every(Number.isFinite)&&x===x2&&+width>0
    stems.set(id,valid?{x,base,tip,radius:+width/2}:null)
  }
  return stems
}

function endpoint(first,beam,stems,byID,view){
  const manual=first.beam==='['
  let x=beam.left
  for(let e=first;e;e=e.next){
    if(byID.get(e.engraved??e.id)!==e||e.page!==view.page||e.stream!==first.stream||e.bar!==first.bar||
      e.voice!==first.voice||!e.pitches.length||!/^(8|16|32|64|128)\.{0,2}$/.test(e.duration))return
    const stem=stems.get(e.engraved??e.id)
    if(!stem||stem.x<=x||stem.x>=beam.right||!close(stem.tip,edge(beam,stem.x))||
      (stem.base-stem.tip)*beam.thickness<=0)return
    // Confirm that the other end of this stem touches a head on this page.
    // At a unison, coincident heads alone cannot identify the voice.
    const u=(view.dx+stem.x)/view.w,v=(view.dy+stem.base)/view.h
    if(!e.heads.some(a=>u>=a.left&&u<=a.left+a.width&&v>=a.top&&v<=a.top+a.height))return
    const last=close(stem.x+stem.radius,beam.right)
    const expected=manual&&e===first?'[':manual&&last?']':''
    if(e.beam!==expected)return
    if(last)return e!==first?e:undefined
    if(e.next?.index!==e.index+1)return
    x=stem.x
  }
}

function segment(points,view,event,last,segments){
  const {left,right,y1,y2,thickness}=points
  const {page,dx,dy,w,h}=view
  const top=Math.min(y1,y2)+Math.min(0,thickness)
  const anchor={a:(event.engraved??event.id)+'/beam',role:'beam',left:(dx+left)/w,top:(dy+top)/h,
    width:(right-left)/w,height:(Math.abs(y2-y1)+Math.abs(thickness))/h}
  const curve=[left,(left+right)/2,right].map(x=>[(dx+x)/w,(dy+edge(points,x)+thickness/2)/h])
  return {role:'beam',operation:'beam',event,last,manual:event.beam==='[',anchor,page,editable:true,segments,curve}
}

export function beamMarks(svg,byID,page){
  const size=/viewBox="0 0 ([\d.]+) ([\d.]+)"/.exec(svg)
  if(!size||!(+size[1]>0&&+size[2]>0))return []
  const marks=[]
  for(const section of svg.split('<g class="system"').slice(1)){
    const pos=/^[^>]*transform="translate\(([-\d.]+) ([-\d.]+)\)"/.exec(section)
    if(!pos||!section.includes('data-role="beam"'))continue
    const view={page,dx:+pos[1],dy:+pos[2],w:+size[1],h:+size[2]}
    if(!Object.values(view).every(Number.isFinite))continue
    const stems=stemsIn(section),groups=new Map()
    for(const [,points,id] of section.matchAll(/<polygon points="([-\d., ]+)" data-role="beam" data-a="([^"]+)\/beam"\/>/g)){
      if(!groups.has(id))groups.set(id,[])
      groups.get(id).push(polygon(points))
    }
    for(const [id,parts] of groups){
      const event=byID.get(id),stem=stems.get(id)
      if(!event||!stem||parts.some(p=>!p))continue
      // The primary beam alone touches the tip of the first stem. A full
      // secondary beam can be just as wide, so width alone is insufficient.
      const main=parts.filter(p=>close(p.left,stem.x-stem.radius)&&close(edge(p,stem.x),stem.tip))
      if(main.length!==1)continue
      const [beam]=main
      const last=endpoint(event,beam,stems,byID,view)
      if(!last)continue
      const segments=[]
      segments.push(segment(beam,view,event,last,segments))
      for(const p of parts){
        if(p===beam)continue
        const offset=p.y1-edge(beam,p.left)
        if(p.left<beam.left||p.right>beam.right||!close(p.thickness,beam.thickness)||
          !close(offset,p.y2-edge(beam,p.right))||offset*beam.thickness<=0)continue
        segments.push(segment(p,view,event,last,segments))
      }
      marks.push(...segments)
    }
  }
  return marks
}
