import {$,el,t} from './ui.js'
import {positionContext} from './selection-context.js'
import {rehearsalDrop} from './rehearsal-target.js'
import {dropTarget,transposeByDrag,displayPitch,movableMark,hitTest,fingerDestination,sharedTransition} from './notation.js'

const pages=$('pages'),drawn=[],ghost=el('div','dropGhost'),target=el('div','dropHalo')
const pct=v=>(v*100)+'%'
let drag,consumed=false

function pin(node,page,x,y){
  node.style.left=pct(x)
  node.style.top=pct(y)
  pages.children[page]?.append(node)
}
function destinationLabel(event){
  const {beat,bar}=positionContext(event)
  return t('Takt ','Bar ')+bar+(beat?' · '+t('Zählzeit ','Beat ')+beat:'')
}

// Keep the prompt visible near the scroll edges without changing the
// scrollable area or the location of the target on the paper.
function showPrompt(paper,rect,x,y){
  const view=pages.getBoundingClientRect()
  paper.append(ghost)
  const half=ghost.offsetWidth/2+6,h=ghost.offsetHeight
  const left=Math.max(view.left+half,Math.min(view.left+pages.clientWidth-half,rect.left+x*rect.width))
  const top=Math.max(view.top+h*1.55+5,Math.min(view.top+pages.clientHeight,rect.top+y*rect.height))
  ghost.style.left=left-rect.left+'px'
  ghost.style.top=top-rect.top+'px'
}

const traced=new Set(['tie','slur','phraseSlur','glissando'])
export function clearMarkTrace(node){
  if(!node.classList.contains('curveTrace'))return
  node.classList.remove('curveTrace')
  node.style.removeProperty('--mark-trace')
}

// Use the same page-relative samples as the hit test. The box adds a
// fixed margin on each side. Subtract its share from percentage coordinates
// so the band and its grips follow the print at every paper width.
const margin=4
function coordinate(fraction,offset=0){
  const px=margin*(1-2*fraction)+offset
  return 'calc('+pct(fraction)+(px<0?' - ':' + ')+Math.abs(px).toFixed(3)+'px)'
}
function trace(node,{role,anchor:a,curve,page}){
  if(!traced.has(role)||!Array.isArray(curve)||curve.length<2||
      !curve.every(p=>Number.isFinite(p?.[0])&&Number.isFinite(p?.[1])))return
  const [width,height]=pages.children[page]?.style.aspectRatio.split('/').map(Number)??[]
  const ratio=height/width
  if(!Number.isFinite(ratio)||ratio<=0)return
  const upper=[],lower=[],ends=[]
  const radius=node.classList.contains('markBox')?2.5:2
  for(let i=0;i<curve.length;i++){
    const [x,y]=curve[i]
    const u=a.width?(x-a.left)/a.width:.5,v=a.height?(y-a.top)/a.height:.5
    // Measure the normal in physical page coordinates, including steep
    // glissandi. A purely vertical offset would disappear on steep lines.
    const before=curve[i-1]??curve[i],after=curve[i+1]??curve[i]
    const dx=after[0]-before[0],dy=(after[1]-before[1])*ratio
    const length=Math.hypot(dx,dy)
    if(!length)return
    const nx=-dy*radius/length,ny=dx*radius/length
    upper.push(coordinate(u,nx)+' '+coordinate(v,ny))
    lower.push(coordinate(u,-nx)+' '+coordinate(v,-ny))
    if(!i||i===curve.length-1)ends.push({left:coordinate(u),top:coordinate(v)})
  }
  node.classList.add('curveTrace')
  node.style.setProperty('--mark-trace','polygon('+upper.concat(lower.reverse()).join(',')+')')
  return ends
}

export function markBox(node,mark){
  clearMarkTrace(node)
  const a=mark.anchor
  const ends=trace(node,mark)
  node.style.width='calc('+pct(a.width)+' + '+(ends?2*margin:7)+'px)'
  node.style.height='calc('+pct(a.height)+' + '+(ends?2*margin:6)+'px)'
  pin(node,mark.page,a.left+a.width/2,a.top+a.height/2)
  return ends
}

export function showSelection(phrase,mark){
  while(drawn.length)drawn.pop().remove()
  if(mark){
    for(const segment of mark.segments){
      const box=el('div','markBox')
      const ends=markBox(box,segment)
      drawn.push(box)
      if(!movableMark(mark)||!mark.last)continue
      for(const edge of ['start','end']){
        const i=edge==='start'?0:-1
        if(segment!==mark.segments.at(i))continue
        const grip=el('div','spanGrip')
        grip.dataset.edge=edge
        grip.title=edge==='start'?t('Anfang verschieben · ⇧ ← →','Move start · ⇧ ← →'):t('Ende verschieben · ← →','Move end · ← →')
        const y=segment.curve?.at(i)[1],a=segment.anchor
        if(ends)Object.assign(grip.style,ends.at(i))
        else if(y!=null&&a.height)grip.style.top=pct(Math.max(0,Math.min(1,(y-a.top)/a.height)))
        box.append(grip)
      }
    }
    return
  }
  if(!phrase?.length)return
  // Highlight the music on each staff separately, including system breaks.
  let band
  const bands=[]
  for(const event of phrase){
    const {staff,page,heads}=event
    if(!band||page!==band.page||staff?.y!==band.y||(!staff&&event.bar!==band.bar)){
      band={page,y:staff?.y,bar:event.bar,left:1,right:0,
        top:staff?staff.y-staff.space:1,bottom:staff?staff.y+5*staff.space:0}
      bands.push(band)
    }
    for(const a of heads){
      band.left=Math.min(band.left,a.left)
      band.right=Math.max(band.right,a.left+a.width)
      band.top=Math.min(band.top,a.top)
      band.bottom=Math.max(band.bottom,a.top+a.height)
    }
  }
  for(const b of bands){
    const box=el('div','phraseBand')
    box.style.width='calc('+pct(b.right-b.left)+' + 12px)'
    box.style.height='calc('+pct(b.bottom-b.top)+' + 6px)'
    pin(box,b.page,(b.left+b.right)/2,(b.top+b.bottom)/2)
    drawn.push(box)
  }
}

export function cancelDrag(){
  const last=drag
  drag=null
  if(last?.frame)cancelAnimationFrame(last.frame)
  last?.range?.clear()
  target.remove()
  ghost.remove()
  pages.classList.remove('dragging','selectingBars')
  if(last&&pages.hasPointerCapture(last.id))pages.releasePointerCapture(last.id)
}
export function dragging(){return !!drag}
export function wasDrag(){
  const flag=consumed
  consumed=false
  return flag
}
export function bindDrag({pick,current,drop,hoverOff,startRange,pitchLabel=displayPitch}){
  pages.addEventListener('pointerdown',e=>{
    if(drag)return
    consumed=false
    if(e.button!==0||!e.isPrimary||e.shiftKey||e.ctrlKey||e.metaKey)return
    const match=pick(e)
    if(!match||match.pitch)return
    const {cell,mark,event}=match
    if(!cell&&(mark&&mark.role!=='grace'?!movableMark(mark):(!event.staff||!event.pitches.length)))return
    drag={id:e.pointerId,x:e.clientX,y:e.clientY,match,index:current(),range:cell&&startRange(cell)}
  })
  // Follow a captured pointer at the viewport edge, including across page gaps.
  function follow(e){
    if(drag.frame)cancelAnimationFrame(drag.frame)
    const rect=pages.getBoundingClientRect()
    const edge=d=>Math.min(1,Math.max(0,1-d/36))
    const speed=(p,lo,hi)=>edge(hi-p)-edge(p-lo)
    const dx=speed(e.clientX,rect.left,rect.right),dy=speed(e.clientY,rect.top,rect.bottom)
    if(!dx&&!dy)return
    const start=performance.now()
    drag.frame=requestAnimationFrame(now=>{
      drag.frame=null
      const {scrollLeft,scrollTop}=pages
      const distance=Math.max(4,Math.min(32,now-start))*.76
      pages.scrollBy(dx*distance,dy*distance)
      if(pages.scrollTop!==scrollTop||pages.scrollLeft!==scrollLeft)update(e)
    })
  }
  function update(e){
    if(!drag||drag.id!==e.pointerId)return
    const {match,index,x,y,id}=drag
    if(index!==current()){cancelDrag();return}
    const {mark,event,head}=match
    if(!consumed){
      if(Math.hypot(e.clientX-x,e.clientY-y)<4)return
      consumed=true
      pages.setPointerCapture(id)
      pages.classList.add(drag.range?'selectingBars':'dragging')
      hoverOff()
    }
    drag.dest=null
    target.remove()
    ghost.remove()
    const under=document.elementFromPoint(e.clientX,e.clientY)
    let paper=under?.closest('.paper')
    // At a scrollbar the viewport can intercept hit-testing. Look just
    // inside it for the sheet, retaining the actual pointer for the beat.
    if(!paper&&under===pages){
      const view=pages.getBoundingClientRect()
      const innerX=Math.min(e.clientX,view.right-20)
      const innerY=Math.min(e.clientY,view.bottom-20)
      const candidate=document.elementFromPoint(innerX,innerY)?.closest('.paper')
      const bounds=candidate?.getBoundingClientRect()
      if(bounds&&e.clientX<bounds.right&&e.clientY<bounds.bottom)paper=candidate
    }
    if((drag.range||(mark&&mark.role!=='grace'))&&e.type==='pointermove')follow(e)
    if(!paper){drag.range?.clear();return}
    const page=Array.prototype.indexOf.call(pages.children,paper)
    const rect=paper.getBoundingClientRect()
    const u=(e.clientX-rect.x)/rect.width,v=(e.clientY-rect.y)/rect.height
    if(drag.range){
      drag.dest=drag.range.move(page,u,v)
      return
    }
    let dest,px,py,name
    target.classList.toggle('barStart',mark?.role==='rehearsal')
    if(mark?.role==='rehearsal'){
      dest=rehearsalDrop(index,mark,page,u,v,rect.width,rect.height)
      if(dest){
        const {event:to,label,swap}=dest
        px=to.box.left
        py=to.staff.y+2*to.staff.space
        target.style.setProperty('--staff-height',pct(to.staff.space*5))
        const place=t('Takt ','Bar ')+to.bar
        if(swap&&!e.altKey){
          name=place+' · '+t('Alt zum Tauschen','Alt to exchange')
          dest=null
        }else name=place+' · '+(swap?mark.value+' ⇄ '+label:
          event.rehearsal.automatic?t('Fortlaufender Buchstabe','Automatic letter'):mark.value)
      }
    }else if(mark?.role==='fingering'&&(mark.headIndex!=null||!event.chord)){
      const hit=hitTest(index.byPage[page]||[],u,v,rect.width,rect.height,false,event)
      dest=hit&&fingerDestination(mark,hit.event,hit.head)
      if(dest){
        const a=dest.event.heads[dest.head],pitch=pitchLabel(dest.event.pitches[dest.head])
        px=a.left+a.width/2
        py=a.top+a.height/2
        if(dest.swap&&!e.altKey){
          name=pitch+' · '+t('Alt zum Tauschen','Alt to swap')
          dest=null
        }else name=mark.value+(dest.swap?' ⇄ ':' → ')+pitch+' · '+destinationLabel(dest.event)
      }
    }else if(mark&&mark.role!=='grace'){
      dest=dropTarget(mark,index.byPage[page]||[],u,v,rect.width,rect.height,match.edge)
      if(dest){
        const a=dest.heads[0]
        px=a.left+a.width/2
        py=a.top+a.height/2
        const label=mark.last?(match.edge==='start'?t('Anfang','Start'):t('Ende','End')):
          sharedTransition(mark)?mark.value+t(' · beide Gabeln',' · both hairpins'):
          mark.role==='articulation'?t('Artikulation','Articulation'):mark.role==='text'?t('Text','Staff text'):mark.value
        const pitch=dest.drums?.[0]??(dest.pitches.length?pitchLabel(dest.pitches[0]):t('Pause','Rest'))
        name=label+' → '+destinationLabel(dest)+' · '+pitch
      }
    }else if(page===event.page&&Math.abs(e.clientX-x)<45){
      const a=mark?.anchor||event.heads[head],step=event.staff.space/2
      const steps=Math.round((y-e.clientY)/rect.height/step)
      dest=mark?transposeByDrag({...event,pitches:[mark.value]},0,steps):transposeByDrag(event,head,steps)
      if(dest){
        px=a.left+a.width/2
        py=a.top+a.height/2-steps*step
        name=pitchLabel(dest)
      }
    }
    drag.dest=dest
    ghost.textContent=name||t('Kein Ziel','No target')
    ghost.classList.toggle('blocked',!dest)
    if(dest)pin(target,page,px,py)
    showPrompt(paper,rect,dest?px:u,dest?py:v)
  }
  pages.addEventListener('pointermove',update)
  pages.addEventListener('scorezoom',cancelDrag)
  // A pinch can finish before the next animation frame resizes the sheet.
  pages.addEventListener('wheel',e=>{if(e.ctrlKey&&e.deltaY)cancelDrag()},{passive:true})
  window.addEventListener('pointerup',e=>{
    if(!drag||drag.id!==e.pointerId)return
    if(consumed)update(e)
    const action=drag
    cancelDrag()
    if(action?.dest)drop(action.match,action.dest)
  },true)
  window.addEventListener('pointercancel',cancelDrag)
  window.addEventListener('blur',cancelDrag)
}
