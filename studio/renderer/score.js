import {$,el,t,imageURL} from './ui.js'

const container=$('pages')
const pages=[], measures=new Map(), markers=[]
let range=null, anchor, current, map, summary, partView, scrollFrame
let followAfter=0, followPending=false
const pct=x=>(x*100)+'%'

const preset=$('zoomPreset')
const steps=[25,33,50,67,75,90,100,110,125,150,175,200,250,300,400,600,800]
let mode='width', zoom=1, wheelFrame, pointer
const limit=z=>Math.min(8,Math.max(.1,z))

function scaleLabels(){
  preset.replaceChildren(new Option(t('Seitenbreite','Page width'),'width'),
    new Option(t('Ganze Seite','Whole page'),'page'),
    ...steps.map(n=>new Option(n+'%',String(n))),new Option('','current'))
  showScale()
}
function showScale(){
  const n=Math.round(zoom*100), label=n+'%'
  const custom=preset.lastElementChild
  const selected=mode||(steps.includes(n)?String(n):'current')
  if(selected==='current'&&custom.text!==label)custom.text=label
  custom.hidden=selected!=='current'
  if(preset.value!==selected)preset.value=selected
  if($('scale').textContent!==label)$('scale').textContent=label
}
scaleLabels()

// Use the paper under the pointer, even when two pages are visible at once.
// Page margins and the gap between sheets stay constant at every scale.
function readingPoint(at){
  const view=container.getBoundingClientRect()
  if(!view.height || !pages.length)return
  const x=at?.clientX??view.left+container.clientWidth/2
  const y=at?.clientY??view.top+view.height*.38
  let low=0,high=pages.length-1
  while(low<high){
    const mid=(low+high)>>>1
    if(pages[mid].page.getBoundingClientRect().bottom<y)low=mid+1
    else high=mid
  }
  const page=pages[low].page
  const box=page.getBoundingClientRect()
  return {page,x,y,u:(x-box.left)/Math.max(1,box.width),v:(y-box.top)/Math.max(1,box.height),number:low+1}
}
function width(at,choose=false){
  if(!container.clientWidth||!pages.length)return
  const {w,h}=pages[0]
  const available=Math.max(1,container.clientWidth-48)
  const base=w*96/25.4
  if(mode==='width')zoom=available/base
  if(mode==='page')zoom=Math.min(available,Math.max(1,container.clientHeight-48)*w/h)/base
  const size=base*zoom+'px'
  if(size!==container.style.getPropertyValue('--paper')||choose){
    at??=visibleFocus()
    const point=readingPoint(at)
    container.dispatchEvent(new Event('scorezoom'))
    container.style.setProperty('--paper',size)
    if(point){
      const box=point.page.getBoundingClientRect()
      if(mode==='page'){
        container.scrollTop+=box.top-container.getBoundingClientRect().top-24
      }else{
        container.scrollLeft+=box.left+point.u*box.width-point.x
        if(at||container.scrollTop>0)container.scrollTop+=box.top+point.v*box.height-point.y
      }
    }
  }
  showScale()
  pageCount()
}
new ResizeObserver(()=>width()).observe(container)

function stopZoom(){
  cancelAnimationFrame(wheelFrame)
  wheelFrame=pointer=null
}
function chooseZoom(next,value){
  stopZoom()
  manualScroll()
  mode=next
  if(!mode)zoom=limit(value)
  width(null,true)
}
function visibleFocus(){
  // The next input position may be on another system or page. A combined
  // selector would find the last written note first in document order.
  const view=container.getBoundingClientRect()
  for(const selector of ['.noteCaret','.markBox','.noteRing','.measureBand[data-edge]','.bar.chosen']){
    for(const node of container.querySelectorAll(selector)){
      const box=node.getBoundingClientRect()
      const x=box.left+box.width/2,y=box.top+box.height/2
      if(x>=view.left&&x<=view.right&&y>=view.top&&y<=view.bottom)
        return {clientX:x,clientY:y}
    }
  }
}
preset.addEventListener('change',()=>{
  const value=preset.value
  if(value!=='current')chooseZoom(value==='page'||value==='width'?value:'',+value/100)
  container.focus({preventScroll:true})
})
export function resize(by) {
  chooseZoom(by===0?'width':'',zoom+by)
}

// Chromium delivers trackpad pinch as Ctrl+wheel, including on macOS.
// Consume it only over the score. Ordinary scrolling remains native.
container.addEventListener('wheel',e=>{
  manualScroll()
  if(!e.ctrlKey||!e.deltaY||!pages.length)return
  e.preventDefault()
  const unit=e.deltaMode===1?16:e.deltaMode===2?container.clientHeight:1
  const delta=Math.max(-25,Math.min(25,e.deltaY*unit))
  mode=''
  zoom=limit(zoom*Math.exp(-delta/100))
  pointer={clientX:e.clientX,clientY:e.clientY}
  if(!wheelFrame)wheelFrame=requestAnimationFrame(()=>{
    wheelFrame=null
    width(pointer)
    pointer=null
  })
},{passive:false})

function pageCount() {
  const point=readingPoint()
  $('pageNo').textContent=point?t('Seite ','Page ')+point.number+' / '+pages.length:''
}
// Only user gestures postpone following. Smooth auto-scroll also fires scroll events.
function manualScroll(){
  followAfter=performance.now()+1500
  followPending=true
}
container.addEventListener('touchmove',manualScroll,{passive:true})
container.addEventListener('pointerdown',e=>{if(e.target===container)manualScroll()})
container.addEventListener('keydown',e=>{
  if(['PageUp','PageDown','Home','End','ArrowUp','ArrowDown','ArrowLeft','ArrowRight'].includes(e.key))manualScroll()
})
container.addEventListener('scroll',()=>{
  if(scrollFrame)return
  scrollFrame=requestAnimationFrame(()=>{scrollFrame=null;pageCount()})
})
export function clearPages() {
  stopZoom()
  for(const p of pages)URL.revokeObjectURL(p.url)
  pages.length=0
  measures.clear()
  markers.length=0
  current=map=summary=partView=null
  followAfter=0
  followPending=false
  select(null)
  container.replaceChildren()
  $('pageNo').textContent=''
}

export function paint(data,seek,play) {
  const position=container.scrollTop, left=container.scrollLeft
  // Keep the picture of every page that looks the same. Its bars are laid out anew.
  const old=new Map()
  for(const page of pages.splice(0)){
    if(old.has(page.svg))URL.revokeObjectURL(page.url)
    else old.set(page.svg,page)
  }
  clearPages()
  map=data.barMap?.bars||[]
  summary=data.summary
  partView=data.partId
  const fragment=document.createDocumentFragment()
  for(const {svg,width_mm:w,height_mm:h,measures:boxes} of data.pages) {
    // Rehearsal letters come from the engraving. Read them as plain text;
    // the SVG itself stays in image context.
    const marks=/<g data-role="rehearsal_mark" data-a="m:(\d+)\/mark" aria-label="([^"]+)"/g
    for(const [,bar,text] of svg.matchAll(marks)){
      const value=text.replace(/&(amp|quot|apos|lt|gt);/g,(_,name)=>({amp:'&',quot:'"',apos:"'",lt:'<',gt:'>'})[name])
      markers.push({bar,value})
    }
    const columns=new Map()
    for(const entry of svg.matchAll(/data-cursor-k="(\d+)" data-cursor-columns="([0-9. :+-]+)"/g)){
      const pairs=entry[2].trim().split(/\s+/).map(item=>item.split(':').map(Number))
      if(pairs.every(([q,x])=>Number.isFinite(q)&&Number.isFinite(x))) columns.set(+entry[1],pairs)
    }
    const page=el('div','paper')
    page.style.aspectRatio=(w||210)+'/'+(h||297)
    const known=old.get(svg)
    old.delete(svg)
    const img=known?.img??el('img'), url=known?.url??imageURL(svg)
    img.alt=t('Seite ','Page ')+(pages.length+1)
    if(!known){
      img.draggable=false
      img.loading=pages.length>1?'lazy':'eager'
      img.src=url
    }
    page.append(img)
    pages.push({page,img,svg,url,w:w||210,h:h||297,boxes})
    for(const m of boxes||[]){
      const area=el('button','bar')
      area.dataset.index=m.k
      Object.assign(area.style,{left:pct(m.left),top:pct(m.top),width:pct(m.width),height:pct(m.height)})
      area.onclick=e=>{
        if(e.shiftKey && anchor!=null)select(anchor,m.k)
        else if(e.detail!==2){select(m.k);seek(m.n)}
      }
      if(play)area.ondblclick=e=>{
        if(!e.shiftKey&&!e.ctrlKey&&!e.metaKey&&!e.altKey)play(m.n)
      }
      measures.set(m.k,{area,box:m,columns:columns.get(m.k)})
      page.append(area)
    }
    fragment.append(page)
  }
  for(const {url} of old.values())URL.revokeObjectURL(url)
  container.append(fragment)
  width()
  container.scrollTop=position
  container.scrollLeft=left
  updateLabels()
}
export function updateLabels(){
  scaleLabels()
  pageCount()
  for(const {area,box} of measures.values()){
    const hint=area.ondblclick?t(' · Doppelklick zum Abspielen',' · Double-click to play'):''
    area.title=t('Takt ','Bar ')+box.n+hint+t(' · Umschalt-Klick für einen Bereich',' · Shift-click for a range')
    area.setAttribute('aria-label',area.title)
  }
  const previous=$('part').value
  $('part').replaceChildren()
  if(!partView)$('part').add(new Option(t('Alle Stimmen','All parts'),''))
  summary?.parts.forEach((p,i)=>{
    const label=p.name || (p.staves===2 && p.instrument==='acoustic grand'?t('Klavier','Piano'):t('Stimme','Part'))
    $('part').add(new Option((i+1)+' · '+label,String(i)))
  })
  if(previous && summary?.parts[previous])$('part').value=previous
  updateRange()
}
function updateRange(){
  if(!range)return
  const [a,b]=range.map(k=>measures.get(k)?.box.n??k+1)
  $('range').textContent=a===b?t('Takt ','Bar ')+a:t('Takte ','Bars ')+a+'–'+b
}
export function select(start,end=start){
  anchor=start
  range=start==null ? null : [Math.min(start,end),Math.max(start,end)]
  // Opening the selection strip on click must not push the bar out from under a double-click.
  const strip=$('selection'), hidden=range===null
  if(strip.hidden!==hidden){
    const top=container.getBoundingClientRect().top
    strip.hidden=hidden
    container.scrollTop+=container.getBoundingClientRect().top-top
  }
  for(const [k,m] of measures)m.area.classList.toggle('chosen',!!range&&k>=range[0]&&k<=range[1])
  updateRange()
}
export function destinations(){
  const labels=summary?.barLabels||[]
  return {labels,markers,bar:labels[anchor??current?.box.k]}
}
// Selection uses zero-based engraving indices. Playback uses printed
// measure numbers, including a possible pickup numbered zero.
export function loopBars(selection){
  if(!map?.length)return
  const [a,b]=selection||range||[0,summary.barLabels.length-1]
  return [measures.get(a)?.box.n,measures.get(b)?.box.n]
}
export function showLoop(loop){
  for(const {area,box} of measures.values()){
    area.classList.toggle('loopStart',box.n===loop?.first)
    area.classList.toggle('loopEnd',box.n===loop?.last)
  }
}
// A part uses its own page and system breaks. Carry musical addresses
// across the switch, including the fixed end of a backwards selection.
export function readingPosition(){
  const {labels,bar}=destinations()
  if(range){
    const edge=anchor===range[0]?range[1]:range[0]
    return {bar,end:labels[edge]}
  }
  if(bar!=null||(!container.scrollTop&&!container.scrollLeft))return {bar}
  const view=container.getBoundingClientRect()
  const point=readingPoint({clientX:view.left+container.clientWidth/2,clientY:view.top+view.height/2})
  if(!point)return {}
  const {u,v,number}=point
  let distance=Infinity,nearest
  for(const box of pages[number-1].boxes||[]){
    const dx=Math.max(0,box.left-u,u-box.left-box.width)
    const dy=Math.max(0,box.top-v,v-box.top-box.height)
    const d=dx*dx+dy*dy
    if(d<distance){distance=d;nearest=labels[box.k]}
  }
  return {bar:nearest}
}
export function restoreReadingPosition({bar,end}){
  if(bar==null)return
  const labels=summary.barLabels
  if(end!=null&&labels.includes(bar)&&labels.includes(end))select(labels.indexOf(bar),labels.indexOf(end))
  jump(bar,true)
}
export function jump(bar,editing){
  const k=summary?.barLabels?.indexOf(bar)
  const target=measures.get(k)
  if(!target)return
  if(!editing)select(k)
  container.focus({preventScroll:true})
  target.area.scrollIntoView({block:'center',inline:'nearest'})
  return target.box.n
}
export function context(){
  if(!range || container.hidden)return ''
  const p=summary?.parts[$('part').value]
  return [$('range').textContent,p?($('part').selectedOptions[0]?.text):''].filter(Boolean).join(' · ')
}

export function follow(time,playing){
  let low=0,high=map?.length||0
  while(low<high) {
    const mid=(low+high)>>>1
    if(map[mid].seconds<=time)low=mid+1
    else high=mid
  }
  const b=map?.[low-1], m=measures.get(b?.measure)
  if(current!==m || !playing) {
    current?.area.classList.remove('playing')
    current=null
    if(playing && m){
      followPending=true
      current=m
      current.area.classList.add('playing')
    }
  }
  if(!playing || !m)return
  if(followPending && !container.hidden && performance.now()>=followAfter){
    followPending=false
    const rect=m.area.getBoundingClientRect(), view=container.getBoundingClientRect()
    if(rect.top<view.top || rect.bottom>view.bottom || rect.left<view.left || rect.right>view.right){
      followAfter=performance.now()+400
      m.area.scrollIntoView({block:'center',inline:'nearest',behavior:'smooth'})
    }
  }
  const fraction=(time-b.seconds)/Math.max(.001,b.end_seconds-b.seconds)
  let x=fraction
  if(m.columns?.length){
    const duration=b.end-b.start, beat=fraction*duration
    let [prev,left]=m.columns[0]
    let next=duration,right=m.box.left+m.box.width
    for(const [q,x] of m.columns) {
      if(q>beat){next=q;right=x;break}
      prev=q;left=x
    }
    x=(left+(right-left)*(beat-prev)/Math.max(.001,next-prev)-m.box.left)/m.box.width
  }
  m.area.style.setProperty('--cursor',pct(Math.max(0,Math.min(1,x))))
}
