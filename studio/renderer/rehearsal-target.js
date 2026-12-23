import {eventID} from './notation.js'

function rectangle(a){
  return a&&[a.left,a.top,a.width,a.height].every(Number.isFinite)&&a.width>0&&a.height>0
}

// Use the very first printed slot on staff 0. An invisible first rest
// must not make a later note or the other piano hand the anchor.
function first(index,entries,k){
  if(!entries||!Number.isSafeInteger(k)||k<0)return null
  let event
  for(const entry of entries){
    if(entry.box?.k!==k||entry.staff?.id!==0||entry.index!==0)continue
    if(event)return null
    event=entry
  }
  if(!event||event.voiceCount>1&&(event.voice!==1||event.voiceIndex!==0)||
      !rectangle(event.box)||event.id!==eventID(event)||index.byID?.get(event.id)!==event||
      !index.byPage?.[event.page]?.includes(event)||typeof event.rehearsal?.value!=='string'||
      !event.heads?.length||!Array.isArray(event.drums??event.pitches))return null
  const head=event.heads[0],root=eventID({stream:event.stream,bar:event.bar,index:event.engravingIndex??0})
  const pitched=(event.drums??event.pitches).length>0
  if(!rectangle(head)||head.role!==(pitched?'note_head':'rest')||
      head.a!==root+(pitched?'/h0':'')||head.line!==event.line||head.col!==event.col)return null
  return event
}

// A free bar has no sign, an occupied bar needs exactly one known sign.
// In particular only the engraving knows the rendered automatic letter.
function printed(index,event){
  const id='m:'+event.bar+'/mark',info=event.rehearsal
  const signs=index.marks?.[event.page]?.filter(m=>m.role==='rehearsal'&&
    (m.event?.bar===event.bar||m.anchor?.a===id))
  if(!info.automatic&&!info.value)return signs?.length===0?null:undefined
  const mark=signs?.[0]
  if(signs?.length===1&&mark.event===event&&mark.page===event.page&&mark.editable&&
      mark.anchor?.role==='rehearsal'&&mark.anchor.a===id&&rectangle(mark.anchor)&&
      typeof mark.value==='string'&&mark.value&&(info.automatic||mark.value===info.value))return mark
}

function destination(index,mark,entries,k){
  const source=mark?.event
  if(mark?.role!=='rehearsal'||!source||source.box?.k===k||
      first(index,index.byPage?.[mark.page],source.box?.k)!==source||printed(index,source)!==mark)return null
  const event=first(index,entries,k)
  if(!event||event.bar===source.bar||event.stream!==source.stream)return null
  const other=printed(index,event)
  if(other===undefined)return null
  if(!other)return {event,swap:false,label:''}
  const a=source.rehearsal,b=event.rehearsal
  if(a.automatic&&b.automatic||!a.automatic&&!b.automatic&&a.value===b.value)return null
  return {event,swap:true,label:other.value}
}

export function rehearsalStep(index,mark,delta){
  if(!index||delta!==1&&delta!==-1)return null
  return destination(index,mark,index.ordered,mark?.event?.box?.k+delta)
}

export function rehearsalDrop(index,mark,page,x,y,width,height){
  const entries=index?.byPage?.[page],marks=index?.marks?.[page]
  if(!entries||!marks||!Number.isSafeInteger(page)||![x,y,width,height].every(Number.isFinite)||
      x<0||x>1||y<0||y>1||width<=0||height<=0)return null
  function hit(a){
    if(!rectangle(a))return false
    const dx=Math.min(2/width,a.width*.2),dy=Math.min(2/height,a.height*.2)
    return x>=a.left-dx&&x<=a.left+a.width+dx&&y>=a.top-dy&&y<=a.top+a.height+dy
  }
  // A boxed letter can straddle a barline, and a long name can extend
  // into several other bars. Its real ink takes priority over the grid.
  const signs=marks.filter(m=>m.role==='rehearsal'&&hit(m.anchor))
  if(signs.length){
    if(signs.length!==1)return null
    const found=destination(index,mark,entries,signs[0].event?.box?.k)
    return found?.swap&&found.event===signs[0].event?found:null
  }
  // Include ledger-line notes even outside the narrow band above the
  // staff. No nearest-system fallback in the white space between systems.
  const heads=new Set(),bars=new Set()
  for(const {box,staff,heads:anchors,graceHeads} of entries){
    if(staff?.id!==0||!box)continue
    if(anchors?.some(hit)||graceHeads?.some(hit))heads.add(box.k)
    if(x>=box.left&&x<box.left+box.width&&staff.space>0&&
        y>=staff.y-3*staff.space&&y<=staff.y+5*staff.space)bars.add(box.k)
  }
  const hits=heads.size?heads:bars
  return hits.size===1?destination(index,mark,entries,hits.values().next().value):null
}
