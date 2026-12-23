// Standard tuning, from the sixth string to the first. A grip keeps the
// pitch classes and the bass, whatever the piano register.
const tuning=[40,45,50,55,59,64]
const bit=note=>1<<(note%12)

export function guitarPitches(shape){
  if(!Array.isArray(shape)||shape.length!==tuning.length)return []
  const notes=[]
  for(const [i,fret] of shape.entries()){
    if(!Number.isInteger(fret)||fret< -1||fret>12)return []
    if(fret>=0)notes.push(tuning[i]+fret)
  }
  return notes.sort((a,b)=>a-b)
}

// Count one optional barre on the lowest stopped fret. It may pass under
// higher stops but never across an open or silenced string.
function rank(shape,low,high){
  let stops=0,run=0,barre=0,strings=0,first=-1,last=-1,groups=0
  for(const [i,fret] of shape.entries()){
    if(fret<low)run=0
    if(fret<0)continue
    if(first<0)first=i
    last=i
    strings++
    if(fret>0)stops++
    if(fret===low){
      if(!run)groups++
      barre=Math.max(barre,++run)
    }
  }
  const fingers=stops-Math.max(0,barre-1)
  const gaps=last-first+1-strings
  if(fingers>4||gaps>1)return Infinity
  // Prefer a continuous strum and a low bass. Reaching the same low fret
  // on both sides of an open string often needs a thumb over the neck.
  const span=high?high-low:0
  const highBass=Math.max(0,tuning[first]+shape[first]-51)
  const reach=3*high+span*span+3*fingers+stops+(groups>1&&stops>2?6:0)
  return reach+6*(6-strings)+2*(5-last)+16*gaps+2*highBass
}

export function guitarShapes(keys){
  if(!Array.isArray(keys)||!keys.length||keys.length>128)return []
  let required=0,count=0,previous=-1
  for(const key of keys){
    if(!Number.isInteger(key)||key<0||key>127||key<previous)return []
    previous=key
    if(required&bit(key))continue
    if(++count>6)return []
    required|=bit(key)
  }
  const bass=bit(keys[0])
  const options=tuning.map(open=>{
    const frets=[]
    for(let fret=0;fret<=12;fret++)if(required&bit(open+fret))frets.push(fret)
    return frets
  })
  const candidates=[],shape=[]
  function search(i,missing,left,low,high,last){
    // At most eight choices per string including mute. Keep all fretted
    // notes within four consecutive frets and prune impossible covers.
    if(left>6-i)return
    if(i===6){
      const cost=rank(shape,low,high)
      if(Number.isFinite(cost))candidates.push({cost,frets:shape.slice()})
      return
    }
    for(const fret of options[i]){
      const note=tuning[i]+fret,pc=bit(note)
      if(note<=last||(last<0&&pc!==bass))continue
      const min=fret?Math.min(low,fret):low,max=Math.max(high,fret)
      if(max-min>3)continue
      shape[i]=fret
      search(i+1,missing&~pc,left-(missing&pc?1:0),min,max,note)
    }
    shape[i]=-1
    search(i+1,missing,left,low,high,last)
  }
  search(0,required,count,13,0,-1)
  candidates.sort((a,b)=>a.cost-b.cost)
  const result=[]
  for(const {frets} of candidates){
    // A quieter subset of a better grip is not another hand position.
    if(result.some(other=>frets.every((f,i)=>f<0||f===other[i])))continue
    result.push(frets)
    if(result.length===5)break
  }
  return result
}
