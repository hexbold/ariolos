// The same small grammar is used by the entry field and the score writer.
// Consume one complete chord. Arbitrary staff text is never a chord suffix.
const chords=[
  /^(?:maj|Maj|MAJ|M(?!in|IN)|Δ)(?:7|9|11|13)?/,
  /^(?:min|Min|MIN|m|-)(?:\((?:maj|Maj|M|Δ)(?:7|9|11|13)\)|(?:maj|Maj|M|Δ)(?:7|9|11|13)|6\/9|69|6|7|9|11|13)?/,
  /^(?:(?:dim|°|ø)(?:7|9)?|o7)/,
  /^(?:aug|\+)(?:7|9|11|13)?/,
  /^(?:7?alt|7\+|5)/,
  /^(?:6\/9|69|6|7|9|11|13)?(?:sus[24]?)?/
]
const limit=64

function qualityParts(text){
  const first=chords.find(pattern=>pattern.test(text)).exec(text)[0]
  if(!first&&/^[b#]/.test(text))return false
  const seen=new Set()
  const extension=/(?:[b#](?:5|9|11|13)|add[b#]?(?:2|4|6|9|11|13)|(?:no|omit)(?:3|5))/y
  let at=first.length
  while(at<text.length){
    const group=text[at]==='('
    if(group)at++
    do{
      extension.lastIndex=at
      const token=extension.exec(text)?.[0]
      if(!token||seen.has(token))return false
      seen.add(token)
      at=extension.lastIndex
      if(group&&text[at]===',')at++
      else if(!group||text[at]===')')break
    }while(at<text.length)
    if(group&&text[at++]!==')')return false
  }
  return {first,extensions:[...seen]}
}

function name(pitch){
  const letter=pitch[0].toUpperCase()
  return (letter==='H'?'B':letter)+pitch.slice(1)
}

export function parseHarmony(text){
  if(typeof text!=='string'||text.length>limit||/[\p{Cc}\u2028\u2029]/u.test(text))return null
  // The native text font leaves U+266F and U+266D blank, even in bold
  // markup. Use the same printable spelling for the score and dialog.
  text=text.replace(/^ +| +$/g,'').replace(/ *([,/]) */g,'$1').replaceAll('♯','#').replaceAll('♭','b')
  if(/^(?:NC|N\.C\.?)$/i.test(text))return {root:'',quality:'',bass:'',value:'N.C.'}
  const pitch=/^[A-Ha-h][b#]?/.exec(text)?.[0]
  if(!pitch)return null
  // A slash followed by a digit belongs to 6/9, not to the bass.
  const slash=/\/([A-Ha-h][b#]?)$/.exec(text)
  const root=name(pitch),bass=slash?name(slash[1]):''
  const quality=text.slice(pitch.length,slash?.index)
  if(!qualityParts(quality))return null
  return {root,quality,bass,value:root+quality+(bass?'/'+bass:'')}
}

const notes={C:0,D:2,E:4,F:5,G:7,A:9,B:11}
const sharps='C C# D D# E F F# G G# A A# B'.split(' ')
const flats='C Db D Eb E F Gb G Ab A Bb B'.split(' ')

function pitchClass(pitch){
  return (notes[pitch[0]]+(pitch[1]==='#'?1:pitch[1]==='b'?-1:0)+12)%12
}

// One compact voicing for audition and the optional backing part. Keep
// alterations as scale degrees until the end (b5 and #11 differ). An
// unspecified altered dominant has no single unambiguous set of pitches.
export function harmonyPitches(text){
  const chord=parseHarmony(text)
  if(!chord?.root)return []
  const {first,extensions}=qualityParts(chord.quality)
  if(['alt','7alt','7+'].includes(first))return []
  const diminished=/^(?:dim|°|ø|o7)/.test(first)
  const minor=/^(?:min|Min|MIN|m(?!aj)|-)/.test(first)
  const major7=/(?:maj|Maj|MAJ|M(?!in|IN)|Δ)/.test(first)
  const sixth=/6/.test(first)
  const high=sixth?0:Number(first.match(/7|9|11|13/)?.[0]||0)
  const tones=new Map([[1,0],[5,diminished?6:/^(aug|\+)/.test(first)?8:7]])
  if(first.includes('sus2'))tones.set(2,2)
  else if(first.includes('sus'))tones.set(4,5)
  else if(first!=='5')tones.set(3,minor||diminished?3:4)
  if(sixth)tones.set(6,9)
  if(high>=7||first.includes('Δ')||first.startsWith('ø'))
    tones.set(7,major7?11:diminished&&!first.startsWith('ø')?9:10)
  if(high>=9||first.includes('69')||first.includes('6/9'))tones.set(9,14)
  if(high===11||(high===13&&minor))tones.set(11,17)
  if(high===13)tones.set(13,21)
  const natural={2:2,4:5,5:7,6:9,9:14,11:17,13:21}
  const changed=new Set()
  for(const token of extensions){
    const degree=Number(token.match(/\d+$/)[0])
    if(changed.has(degree))return []
    changed.add(degree)
    if(/^(no|omit)/.test(token))tones.delete(degree)
    else tones.set(degree,natural[degree]+(token.includes('#')?1:token.includes('b')?-1:0))
  }
  const root=48+pitchClass(chord.root)
  const keys=[...new Set(Array.from(tones.values(),n=>root+n))].sort((a,b)=>a-b)
  if(!chord.bass)return keys
  const bass=pitchClass(chord.bass)
  return [36+bass,...keys.filter(n=>n%12!==bass)]
}

export function harmonyTrack(events,staff,shift=0){
  if(!staff||!events)return []
  const points=[]
  for(const event of events){
    if(event.stream!==staff.stream||(event.voice||1)!==staff.voice)continue
    const symbols=event.postMarks.filter(m=>m?.kind==='harmony')
    if(!symbols.length)continue
    if(!Number.isFinite(event.onset)||!Number.isInteger(event.box.k))return []
    const keys=symbols.length===1?harmonyPitches(symbols[0].value).map(key=>key-shift):[]
    points.push({measure:event.box.k,onset:event.onset,keys})
  }
  return points
}

export function transposeHarmony(text,semitones,preferFlats=false){
  if(!Number.isSafeInteger(semitones)||typeof preferFlats!=='boolean')return null
  const chord=parseHarmony(text)
  if(!chord||!chord.root||semitones%12===0)return chord?.value??null
  const names=preferFlats?flats:sharps
  function move(pitch){
    return names[(pitchClass(pitch)+semitones%12+12)%12]
  }
  const value=move(chord.root)+chord.quality+(chord.bass?'/'+move(chord.bass):'')
  return value.length<=limit?value:null
}
