// The subdivisions are relative to one unmarked rest. They are an input
// guide only. After committing, placement comes from the fresh engraving.
export function valueTicks(value){
  const [base,...dots]=value.split('.')
  return [512,768,896][dots.length]/Number(base)
}

// Only suggest a continuation along the same written voice. The parser
// checks the actual tokens and jump boundaries again before committing.
function available(event,needed){
  let total=0
  for(let at=event;at?.freeRest;at=at.next){
    total+=at.durationTicks??valueTicks(at.duration)
    if(total>=needed)return {bar:at.bar,remainder:total-needed}
    if(!at.next||at.restBarrierAfter||at.next.restBarrierBefore)break
    if(at.bar===at.next.bar)continue
    if(at.drums)break
    if(!!at.voiceCount!==!!at.next.voiceCount)break
    if(at.repeat?.number!==at.next.repeat?.number||at.repeat?.endings?.includes(at.next.bar))break
  }
}

export function carriedTo(event,duration,offset=0){
  const end=available(event,valueTicks(duration)+offset)
  if(end&&end.remainder%4===0&&end.bar!==event.bar)return end.bar
}

function fraction(offset){
  let base=512
  while(offset%2===0&&base>1){offset/=2;base/=2}
  return '+'+offset+'/'+base
}

export function restGrid(event,duration,exact=0,insert=false){
  if(!event?.freeRest||!event.heads.length)return []
  const beat=Number(event.meter?.meter?.split('/')[1]||4)
  const unit=Math.max(parseInt(duration,10),Math.min(beat,4))
  const step=512/unit,total=event.durationTicks??valueTicks(event.duration),needed=valueTicks(duration)
  if(!(step>=4&&total>0))return []
  const {box,heads,next}=event,a=heads[0]
  const first=event.fullRest?box.left+a.width*.55:a.left+a.width/2
  const end=next?.bar===event.bar?Math.min(...next.heads.map(h=>h.left)):box.left+box.width
  if(end<=first)return []
  const grid=[]
  const offsets=[]
  for(let offset=0;offset<total;offset+=step)offsets.push(offset)
  // A staff switch can land between the buttons' regular subdivisions.
  // Preserve that precise beat, even if the current note is too long.
  if(exact>0&&exact<total&&!(exact%4)&&!offsets.includes(exact))offsets.push(exact)
  for(const offset of offsets.sort((a,b)=>a-b)){
    const last=available(event,offset+needed)
    // Rests shorter than a 128th cannot be written with ordinary padding.
    const fits=last&&last.remainder%4===0
    if(offset%4||(!insert&&!fits&&(!exact||(offset&&offset!==exact))))continue
    const x=first+(end-first)*(offset/total)
    grid.push({offset,x,label:offset%step?fraction(offset):offset?'+'+(offset/step)+'/'+unit:''})
  }
  return grid.length>1?grid:[]
}

export function nearestStart(grid,x){
  return grid.reduce((best,p)=>!best||Math.abs(x-p.x)<Math.abs(x-best.x)?p:best,null)
}
