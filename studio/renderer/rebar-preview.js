import {el,t,icon,modal,dismiss,imageURL} from './ui.js'
import {keyName} from './settings.js'
import {instrumentAnchors} from './credits.js'
import {annotationBounds} from './signature-marks.js'

const bars=n=>n+t(n===1?' Takt':' Takte',n===1?' bar':' bars')

// The engraving uses staff spaces in its viewBox. Keep both excerpts at
// the same scale, even if Ariolos selected a different paper size.
function passage(pages,start,count,meter,width){
  const [beats,unit]=meter.split('/').map(Number)
  const duration=128*beats/unit
  const measures=[],breaks=[]
  for(const page of pages){
    if(!page.measures.some(m=>m.k>=start&&m.k<start+count))continue
    const size=/viewBox="0 0 ([\d.]+) ([\d.]+)"/.exec(page.svg.slice(0,512))
    const w=Number(size?.[1]),h=Number(size?.[2])
    const systems=page.svg.matchAll(/<g class="system"[^>]*transform="translate\(([\d.]+) /g)
    const byBar=new Map(),annotations=annotationBounds(page)
    let left
    for(const [i,m] of page.measures.entries()){
      const opening=page.measures[i-1]?.top!==m.top
      const origin=opening?Number(systems.next().value?.[1]):NaN
      if(m.k<start||m.k>=start+count)continue
      if(!w||!h||m.k!==start+measures.length)return
      // Include the system-start clef and final barline, both outside the measure box.
      const x=Math.max(0,origin<=m.left*w?origin-2.5:m.left*w-(opening?9:0.35))
      const ending=page.measures[i+1]?.top!==m.top
      const right=Math.min(w,(m.left+m.width)*w+(ending?1.6:0.11))
      if(opening||left==null||right-left>width){
        left=x
        breaks.push(measures.length*duration)
      }
      const ink=annotations.get(String(m.n))
      const y=Math.max(0,Math.min(m.top*h-6,ink?ink.t-1.25:Infinity))
      const bottom=Math.min(h,Math.max((m.top+m.height)*h+4,ink?ink.b+1.25:0))
      measures.push({page,w,h,x,right,y,bottom})
      byBar.set(String(m.n),measures.at(-1))
    }
    // Include outlying heads, dynamics, text, fingerings and slurs.
    const starts=new Set()
    for(const a of page.anchors||[]){
      const m=byBar.get(/^n:[^.]+\.(\d+):/.exec(a.a)?.[1])
      if(!m||!Number.isFinite(a.top+a.height))continue
      // Continuations on later systems carry their start address. Only
      // the first printed segment belongs to the extent of the start bar.
      if(starts.has(a.a))continue
      starts.add(a.a)
      m.y=Math.max(0,Math.min(m.y,a.top*h-1.25))
      m.bottom=Math.min(h,Math.max(m.bottom,(a.top+a.height)*h+1.25))
    }
  }
  if(measures.length!==count||!count||!(duration>0))return
  return {breaks,measures,duration}
}

// A bar on one page can overlap two systems of the other setting. Show
// that bar in both excerpts so the comparison never cuts a bar in half.
function excerpt({measures,duration},from,to,first){
  const i=Math.min(Math.floor(from/duration),measures.length-1)
  const j=Math.min(Math.ceil(to/duration)-1,measures.length-1)
  const {page,w,h,x}=measures[i]
  let {y,bottom}=measures[i]
  for(let k=i+1;k<=j;k++){
    y=Math.min(y,measures[k].y)
    bottom=Math.max(bottom,measures[k].bottom)
  }
  const width=measures[j].right-x,height=bottom-y
  const label=i===j?t('Takt ','Bar ')+(first+i):t('Takte ','Bars ')+(first+i)+'–'+(first+j)
  return {page,w,h,x,y,width,height,label}
}

// Ranges are half-open in the engraver's event numbering. Recompute
// rectangles for each image crop, including all heads of a chord.
function rings(frame){
  const {page,w,h,x,y,width,height,voices}=frame
  if(!voices?.size)return []
  const result=[]
  for(const anchor of page.anchors||[]){
    if(anchor.role!=='note_head'&&anchor.role!=='rest')continue
    const address=/^n:([a-zA-Z]+\.\d+):(\d+)(?:\/h\d+)?$/.exec(anchor.a)
    if(!address||!voices.get(address[1])?.some(([start,end])=>start<=+address[2]&&+address[2]<end))continue
    const left=anchor.left*w-x,top=anchor.top*h-y
    if(!Number.isFinite(left+top+anchor.width+anchor.height)||anchor.width<=0||anchor.height<=0||
        left>=width||top>=height||left+anchor.width*w<=0||top+anchor.height*h<=0)continue
    const ring=el('span','previewVoice')
    ring.dataset.anchor=anchor.a
    ring.setAttribute('aria-hidden','true')
    Object.assign(ring.style,{left:100*left/width+'%',top:100*top/height+'%',
      width:100*w*anchor.width/width+'%',height:100*h*anchor.height/height+'%'})
    result.push(ring)
  }
  return result
}

function panel(id,title,meter,showNames){
  const figure=el('figure','rebarScore'),caption=el('figcaption'),range=el('span')
  const viewport=el('div','rebarViewport'),clip=el('div','rebarClip'),img=el('img')
  figure.id=id
  caption.append(el('strong','',title),el('span','rebarMeter',meter),range)
  viewport.tabIndex=0
  viewport.setAttribute('role','region')
  viewport.setAttribute('aria-label',[title,meter].filter(Boolean).join(' · '))
  img.draggable=false
  clip.append(img)
  viewport.append(clip)
  figure.append(caption,viewport)
  let visible,url
  function release(){
    if(url)URL.revokeObjectURL(url)
    url=visible=null
  }
  function render(frame){
    const {page,w,h,x,y,width,height,label}=frame
    range.textContent=label
    if(frame.voices)clip.replaceChildren(img,...rings(frame))
    img.alt=[title,meter,label].filter(Boolean).join(' · ')
    clip.style.width='calc(var(--rebarUnit) * '+width+')'
    clip.style.aspectRatio=width+'/'+height
    Object.assign(img.style,{
      left:(-100*x/width)+'%',top:(-100*y/height)+'%',
      width:(100*w/width)+'%',height:(100*h/height)+'%'
    })
    if(visible!==page){
      release()
      visible=page
      // Suppress page furniture in bar excerpts. A title can overlap the
      // padding reserved for tempo, rehearsal marks and outlying notes.
      const score=page.svg.replace('<g class="page-items">','<g class="page-items" display="none">')
      url=imageURL(showNames?score:score.replaceAll('<g data-role="instrument_name"','<g display="none" data-role="instrument_name"'))
      img.src=url
    }
    viewport.scrollLeft=viewport.scrollTop=0
  }
  return {figure,viewport,render,release}
}

function button(id,title,click,symbol){
  const b=el('button')
  b.type='button'
  b.id=id
  if(symbol){
    b.title=title
    b.setAttribute('aria-label',title)
    b.append(icon(symbol))
  }else b.textContent=title
  b.onclick=click
  return b
}

export function showRebarPreview({current,candidate,apply,back}){
  const {start,first,before,after,from,to,ties,staves}=candidate.summary
  const width=staves>2?49:105
  const old=passage(current.pages,start,before,from,width)
  const next=passage(candidate.pages,start,after,to,width)
  const root=el('div','rebarContent'),info=el('div','rebarInfo')
  const count=el('strong'),staff=el('span','',staves+t(staves===1?' System':' Systeme',staves===1?' staff':' staves'))
  const tied=el('span','',ties+t(ties===1?' neuer Haltebogen':' neue Haltebögen',ties===1?' new tie':' new ties'))
  count.append(bars(before),icon('arrow'),bars(after))
  tied.prepend(icon('tie'))
  info.append(count,staff,tied)
  const title=t('Taktwechsel · Vorschau ab Takt ','Time signature · Preview from bar ')+first
  const stops=old&&next?[...new Set([...old.breaks,...next.breaks])].sort((a,b)=>a-b):[]
  const slice=(side,i)=>excerpt(side,stops[i],stops[i+1]??Infinity,Number(first))
  compare({title,root,info,from,to,staves,apply,back,count:stops.length,
    excerpts:i=>[slice(old,i),slice(next,i)]})
}

// Passage edits keep the same bar labels. Show the destination first and,
// for moves and exchanges, include every affected bar at the origin once.
export function showPassagePreview({current,candidate,change,description,apply,back}){
  const exchange=change.operation==='exchange'
  const labels=current.summary.barLabels,indices=new Set()
  function include(first,last){
    const start=labels.indexOf(first),end=labels.indexOf(last)
    if(start>=0)for(let k=start;k<=end;k++)indices.add(k)
  }
  if(change.action==='copyDynamics'){
    include(change.bar,change.end.bar)
  }else if(['batchMarks','batchPitches','batchArticulation','batchRestVisibility'].includes(change.action)){
    const touched=new Set(change.targets.map(p=>p.bar))
    labels.forEach((bar,i)=>{if(touched.has(bar))indices.add(i)})
  }else{
    if(change.to)include(change.to.bar,candidate.summary?.destinationEnd??change.to.bar)
    if(!change.to||exchange||change.operation==='move')include(change.bar,change.endBar??change.end?.bar??change.bar)
  }
  const keys=change.action==='transposeBars'?candidate.summary?.changes:undefined
  if(keys?.at(-1)?.outside)include(keys.at(-1).bar,keys.at(-1).bar)
  const order=[...indices],info=el('div','rebarInfo')
  info.append(el('strong','',description))
  const staffDynamics=candidate.summary?.staffDynamics
  if(staffDynamics)info.append(el('span','passageWarning',
    t('Die Dynamik der Zielzeile gilt weiter. Versetzte Töne können lauter oder leiser klingen.',
      'Moved notes follow the destination dynamics and may sound louder or softer.')))
  else if(change.action==='staffMarks'&&change.replace)info.append(el('span','passageWarning replaceDynamic',
    t('Ersetzt die bisherige Dynamik am Anfang','Replaces existing dynamics at the start')))
  else if(change.replace&&change.voices)info.append(el('span','passageWarning',
    t('Ersetzt nur die zugeordneten Zielstimmen','Replaces only the mapped destination voices')))
  else if(change.replace)info.append(el('span','passageWarning',change.retainEnd?
    t('Ersetzt die Musik am Ziel. Die letzte Note klingt verkürzt weiter.','Replaces music at destination. Keeps the remaining duration of the last note.'):
    t('Ersetzt die Musik am Ziel','Replaces music at destination')))
  const staves=current.summary.parts?.flatMap(p=>p.streams).length||1
  const title=exchange?t('Tauschen · Vorschau','Exchange · Preview'):
    keys?t('Transponieren · Vorschau','Transpose · Preview'):t('Auswahl · Vorschau','Selection · Preview')
  const voiceRanges=new Map()
  for(const {stream,bar,before,after} of candidate.voiceRanges||[]){
    if(!voiceRanges.has(bar))voiceRanges.set(bar,[new Map(),new Map()])
    const ranges=voiceRanges.get(bar)
    ranges[0].set(stream+'.'+bar,before)
    ranges[1].set(stream+'.'+bar,after)
  }
  const signatures=new Map(),keyStatus=el('span','previewKeys')
  if(keys){
    let active
    const changes=new Map(keys.map(c=>[c.bar,c]))
    for(const k of order){
      active=changes.get(labels[k])??active
      if(active)signatures.set(k,active)
    }
    keyStatus.setAttribute('role','status')
    info.append(keyStatus)
  }
  function excerpts(i){
    const k=order[i],state=signatures.get(k)
    if(state){
      const target=keyName(state.key,state.mode)
      keyStatus.textContent=t('Takt ','Bar ')+labels[k]+' · '+(state.outside
        ?target+t(' (nach der Auswahl)',' (after selection)')
        :keyName(state.from,state.mode)+' → '+target)
    }
    return [current,candidate].map((doc,side)=>{
      // One bar at a time, whatever the current time signature.
      const one=passage(doc.pages,k,1,'1/1',105)
      if(!one)return
      const frame=excerpt(one,0,one.duration,Number(labels[k]))
      if(voiceRanges.size)frame.voices=voiceRanges.get(labels[k])?.[side]??new Map()
      return frame
    })
  }
  compare({title,root:el('div','rebarContent'),info,from:'',to:'',staves,apply,back,count:order.length,excerpts,
    highlight:voiceRanges.size>0,
    confirm:staffDynamics?t('Mit Zieldynamik übernehmen','Apply with destination dynamics'):
      exchange?t('Tauschen','Exchange'):change.action==='batchRestVisibility'?
      (change.visible?t('Einblenden','Show'):t('Ausblenden','Hide')):null})
}

// Split or join: one side is a single bar, repeated while the other wraps.
// Insert or delete: show the bar at the same position, or the shorter score's last bar.
export function showBarPreview({current,candidate,change,description,apply,back}){
  const {start,first,before,after,from='',to='',ties,staves,count}=candidate.summary
  const info=el('div','rebarInfo')
  const lengths=el('span')
  lengths.append(bars(before),icon('arrow'),bars(after))
  info.append(el('strong','',description),lengths,el('span','',t('Alle Notenzeilen','All staves')))
  if(ties)info.append(el('span','',ties+t(ties===1?' neuer Haltebogen':' neue Haltebögen',ties===1?' new tie':' new ties')))
  const settings={title:t('Takte · Vorschau','Measures · Preview'),root:el('div','rebarContent'),info,from,to,staves,apply,back}
  if(change.action==='bars'){
    const firstLabel=Number(current.summary.barLabels[0])
    const frame=(doc,k)=>{
      const one=passage(doc.pages,k,1,'1/1',105)
      return one&&excerpt(one,0,one.duration,k+firstLabel)
    }
    return compare({...settings,count,excerpts:i=>[frame(current,Math.min(start+i,before-1)),
      frame(candidate,Math.min(start+i,after-1))]})
  }
  const width=staves>2?49:105
  const left=passage(current.pages,start,before,'1/1',width)
  const right=passage(candidate.pages,start,after,'1/1',width)
  const slice=(side,i)=>{
    const k=Math.min(i,side.breaks.length-1)
    return excerpt(side,side.breaks[k],side.breaks[k+1]??Infinity,Number(first))
  }
  compare({...settings,count:left&&right?Math.max(left.breaks.length,right.breaks.length):0,
    excerpts:i=>[slice(left,i),slice(right,i)]})
}

// The left margin is part of the proof here. Include the printed names
// and bracket on the first system, even when adding a single short bar.
export function showEnsemblePreview({current,candidate,apply,back}){
  const {before,after,staves,previousStaves,label,removed,added}=candidate.summary
  const root=el('div','rebarContent'),info=el('div','rebarInfo')
  const count=el('strong','',t('Instrumente','Instruments')+' · '+before)
  count.append(icon('arrow'),String(after))
  info.append(count,el('span','',label))
  if(added)info.append(el('span','',added+t(' neu',' new')))
  if(removed)info.append(el('span','',removed+t(' entfernt',' removed')))
  const title=t('Besetzung · Vorschau','Instruments · Preview')
  const caption=n=>n+t(n===1?' Zeile':' Zeilen',n===1?' staff':' staves')
  const first=Number(current.summary.barLabels[0])
  const frame=doc=>{
    const one=passage(doc.pages,0,1,'1/1',105)
    if(!one)return
    const box=excerpt(one,0,one.duration,first)
    const names=instrumentAnchors(box.page.svg,doc.summary).filter(a=>a.top*box.h>=box.y&&(a.top+a.height)*box.h<=box.y+box.height)
    const printed=doc===candidate?after:before
    const left=names.length===printed?Math.max(0,Math.min(box.x,...names.map(a=>a.left*box.w))-1.4):0
    box.width+=box.x-left
    box.x=left
    return box
  }
  compare({title,root,info,from:caption(previousStaves),to:caption(staves),staves:Math.max(staves,previousStaves),
    apply,back,showNames:true,count:1,excerpts:()=>[frame(current),frame(candidate)]})
}

function compare({title,root,info,from,to,staves,apply,back,count,excerpts,showNames=false,confirm,highlight=false}){
  const controls=el('div','settingControls')
  const previous=button('rebarBack',t('Zurück','Back'),()=>{dismiss();back()})
  const cancel=button('rebarCancel',t('Abbrechen','Cancel'),dismiss)
  const save=button('rebarApply',confirm??(info.querySelector('.replaceDynamic')?t('Dynamik ersetzen','Replace dynamics'):
    info.querySelector('.passageWarning')?t('Musik ersetzen','Replace music'):t('Übernehmen','Apply')),()=>{dismiss();apply()})
  save.className='primary'
  controls.append(previous,cancel,save)
  const pair=el('div','rebarPair')
  pair.classList.toggle('rebarColumns',staves>2)
  if(highlight){
    const toggle=button('rebarVoices',t('Stimmen markieren','Highlight voices'),()=>{
      toggle.setAttribute('aria-pressed',String(!pair.classList.toggle('hideVoices')))
    })
    toggle.setAttribute('aria-pressed','true')
    toggle.setAttribute('aria-controls','rebarBefore rebarAfter')
    info.append(toggle)
  }
  root.append(info,pair,controls)
  if(!count){
    pair.append(el('p','errorText',t('Notenausschnitt nicht verfügbar.','Score excerpt unavailable.')))
    save.disabled=true
    modal(title,[root],'rebarPreview')
    return
  }
  const a=panel('rebarBefore',t('Vorher','Before'),from,showNames)
  const b=panel('rebarAfter',t('Nachher','After'),to,showNames)
  pair.append(a.figure,b.figure)
  // Keep the same instruments visible when scrolling an orchestral score.
  if(!showNames)for(const [here,there] of [[a,b],[b,a]])here.viewport.onscroll=()=>{
    if(Math.abs(here.viewport.scrollTop-there.viewport.scrollTop)>1)
      there.viewport.scrollTop=here.viewport.scrollTop
  }
  const navigation=el('div','rebarNav'),position=el('span')
  let index=0
  const prev=button('rebarPrev',t('Voriger Abschnitt','Previous section'),()=>show(index-1),'arrow')
  const forward=button('rebarNext',t('Nächster Abschnitt','Next section'),()=>show(index+1),'arrow')
  position.setAttribute('role','status')
  navigation.append(prev,position,forward)
  navigation.hidden=count===1
  info.append(navigation)
  function show(i){
    if(i<0||i>=count)return
    index=i
    const [left,right]=excerpts(i)
    if(!left||!right){
      save.disabled=true
      pair.replaceChildren(el('p','errorText',t('Notenausschnitt nicht verfügbar.','Score excerpt unavailable.')))
      navigation.hidden=true
      return
    }
    const width=Math.max(left.width,right.width)
    pair.classList.toggle('rebarColumns',staves>2||(staves===2&&width<=46))
    pair.style.setProperty('--rebarWidth',width)
    pair.style.setProperty('--rebarHeight',Math.max(left.height,right.height))
    a.render(left)
    b.render(right)
    if(highlight){
      // Start on the mapped staff even when both previews scroll vertically.
      const view=b.viewport.querySelector('.previewVoice')?b.viewport:a.viewport
      const first=view.querySelector('.previewVoice')
      if(first){
        const y=first.getBoundingClientRect().top-view.getBoundingClientRect().top
        a.viewport.scrollTop=b.viewport.scrollTop=Math.max(0,y-view.clientHeight*.4)
      }
    }
    const focus=document.activeElement
    prev.disabled=i===0
    forward.disabled=i===count-1
    if(focus===prev&&prev.disabled)forward.focus()
    if(focus===forward&&forward.disabled)prev.focus()
    position.textContent=t('Abschnitt ','Section ')+(i+1)+' / '+count
  }
  root.onkeydown=e=>{
    if(e.target.closest('.rebarViewport')||e.metaKey||e.altKey||e.ctrlKey)return
    if(e.key==='ArrowLeft'||e.key==='ArrowRight'){
      e.preventDefault()
      show(index+(e.key==='ArrowLeft'?-1:1))
    }
  }
  modal(title,[root],'rebarPreview',()=>{a.release();b.release()})
  show(0)
  previous.focus()
}
