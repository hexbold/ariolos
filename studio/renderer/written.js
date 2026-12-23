// Only commands that read or produce spelled pitches need conversion.
// Timing, expression and score-wide operations still use the full score.
export function usesWrittenPitch({action,operation}){
  return ['input','pitch','transpose','add','accidental','batchPitches','batchArticulation','keyChange','grace','harmony'].includes(action)||
    (action==='range'&&['interval','transpose','respell'].includes(operation))
}

export function asDisplayed(doc,change){
  return doc.written&&usesWrittenPitch(change)?{...change,part:doc.partId,written:doc.written}:change
}

// Intervals from the sounding pitch in score.ly to the written note.
// An instrument's playback sound does not uniquely identify its tuning.
export const writtenIntervals=Object.freeze({
  bb:{steps:1,semitones:2},
  a:{steps:2,semitones:3},
  eb:{steps:5,semitones:9},
  f:{steps:4,semitones:7},
  bb8:{steps:8,semitones:14},
  '8va':{steps:7,semitones:12},
  '8vb':{steps:-7,semitones:-12},
})

export function writtenInterval(id){
  return typeof id==='string'&&Object.hasOwn(writtenIntervals,id)?writtenIntervals[id]:null
}

export function writtenLabel(id,de){
  if(!writtenInterval(id))return ''
  return {bb:de?'B':'Bb',a:'A',eb:de?'Es':'Eb',f:'F',bb8:de?'B - 8':'Bb - 8','8va':'8va','8vb':'8vb'}[id]
}
