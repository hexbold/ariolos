import {bounds,outlines,include} from './signature-marks.js'

function textBox(run,x,y,scale,paths,size){
  const box={l:Infinity,r:-Infinity,t:Infinity,b:-Infinity}
  const glyph=/<use href="#(t\w+)"(?: x="([-\d.]+)")?(?: y="([-\d.]+)")?\/>/y
  while(glyph.lastIndex<run.length){
    const m=glyph.exec(run)
    if(!m||!paths.has(m[1]))return
    const u=x+scale*Number(m[2]||0),v=y+scale*Number(m[3]||0)
    if(!Number.isFinite(u+v))return
    include(box,paths.get(m[1]),u,v,scale)
  }
  const {l,r,t,b}=box
  if(!(l>=0&&t>=0&&r>l&&b>t&&r<=size[1]&&b<=size[2]))return
  return {left:l/size[1],top:t/size[2],width:(r-l)/size[1],height:(b-t)/size[2]}
}

// Page titles are not note anchors. Each printed line, including a wrapped
// subtitle, has its own h: identifier and glyphs in page coordinates. Read
// only those glyphs and their numeric geometry. The SVG stays in its image.
export function creditAnchors(svg){
  const start=svg.indexOf('<g class="page-items">')
  if(start<0)return []
  const end=svg.indexOf('\n</g>',start)
  const size=/viewBox="0 0 ([\d.]+) ([\d.]+)"/.exec(svg.slice(0,512))
  if(end<0||!(+size?.[1]>0&&+size[2]>0))return []
  const header=svg.slice(start,end)
  if(!header.includes('data-role="title"'))return []
  const paths=outlines(svg.slice(0,start)),anchors=[]
  const lines=/<g data-role="title" data-a="h:(title|subtitle|composer|poet|opus)" aria-label="[^"]+" transform="translate\(([-\d.]+) ([-\d.]+)\) scale\(([\d.]+)\)">((?:<use [^>]*\/>)+)<\/g>/g
  for(const [,field,x,y,scale,run] of header.matchAll(lines)){
    const box=textBox(run,+x,+y,+scale,paths,size)
    if(box)anchors.push({a:'h:'+field,field,...box})
  }
  return anchors
}

// Staff numbers count printed staves. Group numbers also include orchestral
// brackets, so match a piano's actual brace to the bottom of its lower staff.
function systemParts(section,parts){
  const lines=new Map(),targets=new Map(),pairs=[]
  const staff=/<path d="([ML\d. -]+)" stroke-width="[\d.]+" data-role="staff_line" data-a="s:(\d+)"/g
  for(const [,d,n] of section.matchAll(staff))lines.set(+n,lines.has(+n)?null:bounds(d))
  let first=0
  for(const part of parts){
    if(!Number.isSafeInteger(part?.staves)||part.staves<1)return new Map()
    const last=first+part.staves-1,stream=part.streams?.[0]
    const top=lines.get(first)?.t,bottom=lines.get(last)?.b
    if(typeof stream==='string'&&stream&&bottom>top&&(!part.stream_staves||part.stream_staves[stream]===1)){
      const target={part,stream,bottom,center:(top+bottom)/2}
      if(part.staves===1)targets.set('s:'+first,target)
      else if(part.staves===2)pairs.push(target)
    }
    first=last+1
  }
  const braces=/<use href="#\w+" transform="translate\([-\d.]+ ([-\d.]+)\) scale\([\d.]+\)" data-role="brace" data-a="(g:\d+)"/g
  for(const [,y,id] of section.matchAll(braces)){
    const matches=pairs.filter(p=>Math.abs(p.bottom-y)<.1)
    targets.set(id,!targets.has(id)&&matches.length===1?matches[0]:null)
  }
  return targets
}

export function instrumentAnchors(svg,summary){
  if(!Array.isArray(summary?.parts)||!svg.includes('data-role="instrument_name"'))return []
  const size=/viewBox="0 0 ([\d.]+) ([\d.]+)"/.exec(svg.slice(0,512)),end=svg.indexOf('</defs>')
  if(end<0||!(+size?.[1]>0&&+size[2]>0))return []
  const paths=outlines(svg.slice(0,end)),anchors=[]
  const runs=/<g data-role="instrument_name" data-a="([sg]:\d+)\/(name|short)" aria-label="([^"]+)" transform="translate\(([-\d.]+) ([-\d.]+)\) scale\(([\d.]+)\)">((?:<use [^>]*\/>)+)<\/g>/g
  for(const section of svg.split('<g class="system"').slice(1)){
    const pos=/^ data-system="\d+" transform="translate\(([-\d.]+) ([-\d.]+)\)">/.exec(section)
    if(!pos||!section.includes('data-role="instrument_name"'))continue
    const targets=systemParts(section,summary.parts)
    for(const [,id,kind,raw,x,y,scale,run] of section.matchAll(runs)){
      const target=targets.get(id)
      if(!target)continue
      const {part,stream,center}=target
      const label=raw.replace(/&(amp|quot|apos|lt|gt);/g,(_,name)=>({amp:'&',quot:'"',apos:"'",lt:'<',gt:'>'})[name])
      if(label!==(kind==='name'?part.name:part.short_name))continue
      const box=textBox(run,+pos[1]+Number(x),+pos[2]+Number(y),+scale,paths,size)
      if(!box||(box.left+box.width)*size[1]>+pos[1])continue
      if(Math.abs((box.top+box.height/2)*size[2]-pos[2]-center)>.5)continue
      anchors.push({a:id+'/'+kind,stream,...box})
    }
  }
  return anchors
}

export function creditAt(anchors,x,y){
  let match
  for(const a of anchors){
    if(!(x>=a.left&&x<=a.left+a.width&&y>=a.top&&y<=a.top+a.height))continue
    if(match&&(match.field!==a.field||match.stream!==a.stream))return
    match=a
  }
  return match
}

const names={
  title:['Titel','title'],subtitle:['Untertitel','subtitle'],opus:['Opus','opus'],
  composer:['Komponist','composer'],poet:['Textdichter','lyricist']
}

export function bindCredits({getDocument,openEnsemble}){
  const pages=document.getElementById('pages'),modal=document.getElementById('modal')
  const cache=new WeakMap(),hover=document.createElement('div')
  hover.className='noteHover onMark'
  hover.setAttribute('aria-hidden','true')
  let current
  function clear(){
    if(!current)return
    current.image.removeAttribute('title')
    current.image.style.removeProperty('cursor')
    hover.remove()
    current=null
  }
  function hit(e){
    if(e.defaultPrevented||e.shiftKey||e.ctrlKey||e.altKey||e.metaKey||modal.open||pages.classList.contains('dragging'))return
    const page=e.target.closest('.paper')
    if(!page||page.parentElement!==pages)return
    const image=page.firstElementChild
    if(image?.tagName!=='IMG'||(e.target!==page&&e.target!==image))return
    const doc=getDocument()
    const sheet=doc?.pages[Array.prototype.indexOf.call(pages.children,page)]
    if(!sheet)return
    if(!cache.has(sheet)||cache.get(sheet).summary!==doc.summary){
      const anchors=creditAnchors(sheet.svg)
      if(openEnsemble)anchors.push(...instrumentAnchors(sheet.svg,doc.summary))
      cache.set(sheet,{summary:doc.summary,anchors})
    }
    const {anchors}=cache.get(sheet)
    if(!anchors.length)return
    const r=page.getBoundingClientRect()
    const anchor=creditAt(anchors,(e.clientX-r.left)/r.width,(e.clientY-r.top)/r.height)
    if(anchor)return {doc,page,image,anchor}
  }
  pages.addEventListener('pointermove',e=>{
    const match=!e.buttons&&e.pointerType!=='touch'&&hit(e)
    if(!match){clear();return}
    if(current?.anchor===match.anchor&&current.image===match.image)return
    clear()
    current=match
    const {anchor:a,image,page}=match
    const [de,en]=a.stream?['Besetzung','ensemble']:names[a.field]
    image.title=document.documentElement.lang==='de'?de+' bearbeiten':'Edit '+en
    image.style.cursor='pointer'
    delete hover.dataset.credit
    delete hover.dataset.instrument
    if(a.stream)hover.dataset.instrument=a.stream
    else hover.dataset.credit=a.field
    const pct=n=>n*100+'%'
    Object.assign(hover.style,{left:pct(a.left+a.width/2),top:pct(a.top+a.height/2),
      width:pct(a.width),height:pct(a.height)})
    page.append(hover)
  })
  for(const event of ['pointerleave','pointercancel','scroll'])pages.addEventListener(event,clear)
  // Capture before the note editor can dismiss the current selection.
  // Resolve the live document again for clicks without a hover (e.g. touch).
  pages.parentElement.addEventListener('click',async e=>{
    if(e.button!==0)return
    const match=hit(e)
    if(!match)return
    e.preventDefault()
    e.stopPropagation()
    clear()
    if(match.anchor.stream)return openEnsemble(match.anchor.stream)
    const {file,hash}=match.doc
    const {openSettings}=await import('./settings.js')
    const doc=getDocument()
    if(!modal.open&&doc?.file===file&&doc.hash===hash&&match.page.isConnected)
      await openSettings({file,hash,focus:match.anchor.field})
  },true)
}
