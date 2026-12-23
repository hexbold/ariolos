const limit=12
const byte=n=>Number.isInteger(n)&&n>=0&&n<=127

// Each Web MIDI event carries one complete message. The clock starts on
// the first attack, so a held note is entered even without a key release.
export function midiStep({windowMs=65,channel=0,onStart,onStep,onKey,onError}){
  if(!Number.isInteger(channel)||channel<0||channel>16)throw new RangeError('Invalid MIDI channel')
  if(!Number.isFinite(windowMs)||windowMs<0||windowMs>0x7fffffff)throw new RangeError('Invalid MIDI step window')
  const held=new Map()
  let group

  function finish(commit){
    if(!group)return
    const {timer,keys,resolve}=group
    group=null
    clearTimeout(timer)
    const notes=commit&&keys.size<=limit?[...keys].sort((a,b)=>a-b):null
    resolve?.(notes)
    if(notes)onStep?.(notes)
  }

  // One light per pitch: keep it on until the last channel holding it releases.
  function release(midi,ch){
    const channels=held.get(midi)
    if(!channels)return
    if(ch&&(!channels.delete(ch)||channels.size))return
    held.delete(midi)
    onKey?.(midi,0)
  }
  function silence(ch){
    if(!ch||group?.channel===ch)finish(false)
    for(const midi of held.keys())release(midi,ch)
  }
  function reset(){
    silence(0)
  }

  function receive(data,timeStamp){
    if(!Array.isArray(data)&&!(data instanceof Uint8Array))return
    const [status,midi,value]=data
    if(status===0xff&&data.length===1)return reset()
    if(data.length!==3||!Number.isInteger(status)||status<0x80||status>0xbf||!byte(midi)||!byte(value))return
    const ch=(status&15)+1,type=status&0xf0
    if(channel&&channel!==ch)return
    if(type===0xb0){
      // All Sound Off and All Notes Off, including channel mode changes.
      if(midi===120||midi>=123)silence(ch)
      return
    }
    if(type===0x80||(type===0x90&&value===0)){
      release(midi,ch)
      if(group?.channel===ch&&group.keys.has(midi))finish(true)
      return
    }
    if(type!==0x90)return
    // Two attacks delivered together after a busy frame can still have
    // distinct event times. Tests and non-DOM callers can omit that clock.
    const now=Number.isFinite(timeStamp)?timeStamp:Date.now()
    if(group&&(group.channel!==ch||group.keys.has(midi)||now>=group.until))finish(true)
    if(!group){
      // Reserve the step's place in the edit queue before the next
      // duration, rest or cursor command can overtake this first attack.
      const step=onStart&&Promise.withResolvers()
      group={channel:ch,keys:new Set(),until:now+windowMs,
        resolve:step?.resolve,timer:windowMs?setTimeout(()=>finish(true),windowMs):undefined}
      if(step)onStart(step.promise)
      if(!group)return
    }
    group.keys.add(midi)
    if(!held.has(midi))held.set(midi,new Set())
    held.get(midi).add(ch)
    onKey?.(midi,value)
    // Reject the whole chord once. Its later attacks must not become a
    // second, truncated edit while the same window is still open.
    if(group?.keys.size===limit+1){
      group.resolve?.(null)
      onError?.('limit')
    }
    if(windowMs===0)finish(true)
  }
  return {receive,reset}
}
