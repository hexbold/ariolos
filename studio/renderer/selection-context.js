// Separate tuplets may reach the same printed beat by adding
// different fractions. Ignore only arithmetic noise, never a subdivision.
export function sameBeat(a,b){
  return Number.isFinite(a)&&Number.isFinite(b)&&Math.abs(a-b)<=Number.EPSILON*8*Math.max(1,a,b)
}

function gcd(a,b){
  while(b)[a,b]=[b,a%b]
  return a
}

// Onsets are measured in 512ths of a whole note. The written denominator
// defines the counting unit, including in compound and grouped meters.
function beatAt({onset,tuplet},count,unit){
  if(!Number.isFinite(onset)||onset<0||onset>=count*512/unit)return ''
  let ticks=onset,scale=1
  if(!Number.isSafeInteger(ticks)){
    // Inside a tuplet only its parsed ratio can explain fractional ticks.
    // Recover the exact integer on that grid, allowing floating point noise.
    scale=tuplet?.actual
    if(!Number.isSafeInteger(scale)||scale<2)return ''
    const scaled=onset*scale
    ticks=Math.round(scaled)
    if(!Number.isSafeInteger(ticks)||Math.abs(scaled-ticks)>scaled*Number.EPSILON*2)return ''
  }
  const length=scale*(512/unit)
  if(!Number.isSafeInteger(length))return ''
  const whole=1+Math.floor(ticks/length),remainder=ticks%length
  if(!remainder)return String(whole)
  const factor=gcd(remainder,length)
  return whole+' + '+(remainder/factor)+'/'+(length/factor)
}

export function positionContext(event,summary){
  const point=event?.event??event
  const stream=point?.stream
  if(!stream)return {part:'',voice:'',bar:'',beat:'',unit:''}
  const parts=summary?.parts?.filter(p=>p.streams?.includes(stream))
  const part=(parts?.length===1&&parts[0].name?.trim())||stream
  const number=point.voice??(point.voiceCount>1?'':1)
  const voice=Number.isSafeInteger(number)&&number>0?number:''
  const bar=point.bar??''
  const meter=/^([1-9]\d{0,2})\/(1|2|4|8|16|32|64|128)$/.exec(point.meter?.meter)
  const unit=meter&&+meter[1]<=256?+meter[2]:''
  // Repeat brackets and barlines use the first event as an edit address,
  // even when a closing stroke appears at the far end of the bar.
  const boundary=event.role==='repeat'||event.role==='barline'
  const beat=unit&&!boundary?beatAt(point,+meter[1],unit):''
  return {part,voice,bar,beat,unit}
}
