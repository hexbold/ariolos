import {valueTicks} from './entry-grid.js'

// Keep the desired time, not the selected note's attack. Crossing
// a held note or an unwriteable tuplet subdivision must not move that time.
export function staffStep(grid,index,event,direction,desiredOnset=event?.onset,preferredVoice=event?.voice||1){
  if((direction!==1&&direction!==-1)||!event?.staff||index?.byID.get(event.id)!==event||
      !Number.isFinite(desiredOnset)||desiredOnset<0)return null
  const {k,row}=grid.corner(event)
  const cell=grid.select({k,row:row+direction})
  if(!cell)return null
  return atBeat(cell.events.filter(note=>note.staff.id===event.staff.id+direction&&note.bar===event.bar),
    desiredOnset,preferredVoice)
}

// Part switches use the same time and voice rules as moving between staves.
export function atBeat(events,desiredOnset,preferredVoice=1){
  if(!Number.isFinite(desiredOnset)||desiredOnset<0)return null

  // Compare in performed 512ths, allowing only for floating point error
  // from scaling a series of tuplets. Never round a triplet onto the grid.
  const epsilon=1e-8
  let target,rank=Infinity
  for(const note of events){
    if(!Number.isFinite(note.onset))continue
    const delta=desiredOnset-note.onset
    const exact=Math.abs(delta)<epsilon
    if(!exact){
      const written=note.durationTicks??valueTicks(note.duration)
      const length=note.tuplet?written*note.tuplet.normal/note.tuplet.actual:written
      if(!(delta>0&&delta<length-epsilon))continue
    }
    // Prefer a real attack over an earlier sustained event. Break ties by
    // the remembered voice, then by the staff's ordinary reading order.
    const score=(exact?0:2)+Number((note.voice||1)!==preferredVoice)
    if(score<rank){target=note;rank=score}
    if(rank===0)break
  }
  if(!target)return null
  const delta=desiredOnset-target.onset
  // Padding is spelled with ordinary rests down to a 128th. A marked
  // rest, a tuplet or a fractional beat cannot receive an interior offset.
  const offset=target.freeRest&&delta>0&&delta%4===0&&target.onset%4===0?delta:0
  return {event:target,offset,onset:desiredOnset}
}
