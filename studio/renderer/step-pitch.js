import {letterPitch,sameVoice} from './notation.js'
import {valueTicks} from './entry-grid.js'

// Natural notes on the third line. Keep the written octave for transposing
// clefs, then apply the same key-signature spelling as direct letter input.
const middle=new Map([
  ['treble',"b'"],['bass','d'],['alto',"c'"],['tenor','a'],
  ['soprano',"g'"],['mezzosoprano',"e'"],['baritone','f'],['varbaritone','f'],
  ['subbass','b,'],['french',"d''"],['treble_8','b'],['treble^8',"b''"],
  ['bass_8','d,'],['bass^8',"d'"],
])

export function rhythmPitch(event){
  if(typeof event?.clef!=='string')return null
  const pitch=middle.get(event.clef.replace(/^"([^"]+)"$/,'$1'))
  return pitch?letterPitch(pitch[0],event,pitch):null
}

function continuous(from,to){
  if(!to||from.gapAfter||!sameVoice(from,to)||!!from.voiceCount!==!!to.voiceCount)return false
  if(from.bar===to.bar)return to.index===from.index+1
  if(+to.bar!==+from.bar+1||(to.voiceIndex??to.index)!==0||to.onset!==0)return false
  // A spacer at the end of a bar has no anchor. Check the written end
  // wherever the meter is known, including scaled full rests and tuplets.
  const meter=/(\d+)\/(\d+)$/.exec(from.meter?.meter)
  const end=from.bar==='0'?(from.pickup?.duration&&valueTicks(from.pickup.duration)):
    meter&&512*Number(meter[1])/Number(meter[2])
  if(!end)return true
  const duration=from.durationTicks??valueTicks(from.duration)
  const length=from.tuplet?duration*from.tuplet.normal/from.tuplet.actual:duration
  return Math.abs(from.onset+length-end)<1e-8
}

// A pitch correction may start on a tied continuation; the pitch action follows
// that head back through its tie chain. Advancing visits only newly sounding pitches.
export function repitchPoint(event,head=0,advance=false){
  if(!event?.pitches)return null
  if(!Number.isSafeInteger(head)||head<0)head=0
  if(!advance&&event.pitches.length)return {event,head:event.pitches[head]?head:0}
  while(continuous(event,event.next)){
    const previous=event
    event=event.next
    if(!event.pitches.length)continue
    // Chord order and even the number of heads can change across a tie.
    const held=new Set(previous.pitches.filter((_,i)=>previous.tied||previous.headMarks?.[i]?.tied))
    if(event.pitches[head]&&!held.has(event.pitches[head]))return {event,head}
    const attack=event.pitches.findIndex(pitch=>!held.has(pitch))
    if(attack>=0)return {event,head:attack}
  }
  return null
}
