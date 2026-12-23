// A staff may contain multiple streams. Select all of its voices together.
// The two corners keep their direction when Shift crosses the fixed corner.
export function staffRows(summary){
  const rows=[]
  for(const part of summary.parts){
    const groups=new Map()
    for(const [i,stream] of part.streams.entries()){
      const n=part.stream_staves?.[stream]??i+1
      if(!groups.has(n))groups.set(n,[])
      groups.get(n).push(stream)
    }
    for(const [n,streams] of [...groups].sort(([a],[b])=>a-b)){
      rows.push({streams,name:part.name||streams[0],number:groups.size>1||part.staves>1?n:null})
    }
  }
  return rows
}

export function barGrid(summary,index,hiddenRests=[]){
  const rows=staffRows(summary),labels=summary.barLabels
  const byStream=new Map(rows.flatMap((row,i)=>row.streams.map(s=>[s,i])))
  // A part consisting entirely of spacers may lack its staff assignment
  // in the native summary. Never infer that mapping from stream order.
  const known=summary.streams??summary.parts.flatMap(p=>p.streams)
  const complete=known.length===byStream.size&&known.every(s=>byStream.has(s))&&
    (summary.parts.some(p=>p.staves==null)||rows.length===summary.parts.reduce((n,p)=>n+p.staves,0))
  const cells=new Map(),byPage=[]
  function addBand(point){
    if(!byStream.has(point.stream)||!point.staff)return
    byPage[point.page]??=[]
    byPage[point.page].push(point)
  }
  for(const event of index.ordered){
    const row=byStream.get(event.stream)
    if(row==null||!event.staff)continue
    const id=event.stream+'.'+event.bar
    if(!cells.has(id)){cells.set(id,[]);addBand(event)}
    cells.get(id).push(event)
  }
  for(const [id,point] of index.barCells||[])if(!cells.has(id))addBand(point)
  const corner=event=>({k:event.box.k,row:byStream.get(event.stream)})
  function select(base,edge=base){
    const top=Math.min(base.row,edge.row),bottom=Math.max(base.row,edge.row)
    const start=Math.min(base.k,edge.k),end=Math.max(base.k,edge.k)
    if(!rows[top]||!rows[bottom]||labels[start]==null||labels[end]==null)return
    const streams=rows.slice(top,bottom+1).flatMap(r=>r.streams)
    const events=[],bands=[]
    let partial=!complete
    for(let k=start;k<=end;k++){
      for(let r=top;r<=bottom;r++){
        let first,printed
        for(const stream of rows[r].streams){
          const id=stream+'.'+labels[k],group=cells.get(id),cell=index.barCells?.get(id)
          if(!group&&!cell)return
          if(cell?.partial||!group)partial=true
          if(!group){printed??=cell;continue}
          first??=group[0]
          events.push(...group)
        }
        bands.push({event:first??printed,edge:k===edge.k&&r===edge.row})
      }
    }
    return {base,edge,top,bottom,start,end,bar:labels[start],endBar:labels[end],streams,events,bands,partial}
  }
  function at(page,x,y){
    return byPage[page]?.find(({staff,box})=>x>=box.left&&x<box.left+box.width&&
      y>=staff.y-.35*staff.space&&y<=staff.y+4.35*staff.space)
  }
  function destination(source,k,row){
    if(!Number.isInteger(k)||!Number.isInteger(row))return
    const span=source.bottom-source.top+1
    if(row<0||row+span>rows.length||k<0||k+source.end-source.start>=labels.length)return
    const streams=rows.slice(row,row+span).flatMap(r=>r.streams)
    if(streams.length===source.streams.length)return {bar:labels[k],streams}
  }
  return {rows,labels,corner,select,at,destination,complete,hiddenRests}
}

export function barPitches(selection){
  return selection.events.flatMap(({stream,bar,index,pitches})=>
    pitches.map((pitch,head)=>({stream,bar,index,head,pitch})))
}
