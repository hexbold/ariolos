'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const { harmonyPitches, harmonyTrack, transposeHarmony } = require('../renderer/harmony.js')

test('audition chord quality, slash bass and altered degrees without guessing a voicing for ambiguous text', () => {
  for (const [symbol, notes] of Object.entries({
    C: [48,52,55], 'C/E': [40,48,55], 'Cmaj7/E': [40,48,55,59], 'G7/B': [47,55,62,65],
    'C/Eb': [39,48,52,55], 'C5': [48,55], 'Cm6': [48,51,55,57], 'C6/9': [48,52,55,57,62],
    'CMin7': [48,51,55,58], 'CMIN9': [48,51,55,58,62], 'Cm(Maj7)': [48,51,55,59],
    'C7sus4': [48,53,55,58], 'Csus2': [48,50,55], 'Cdim7': [48,51,54,57], 'Cø': [48,51,54,58],
    'C#m7b5': [49,52,55,59], 'C+7': [48,52,56,58], 'C7(#9,b13)': [48,52,55,58,63,68],
    'Cmaj7add#11': [48,52,55,59,66], 'C7no3': [48,55,58], 'Cm9omit5': [48,51,58,62],
    'C13': [48,52,55,58,62,69], 'CΔ': [48,52,55,59], 'C7alt': [], 'C7+': [], 'C7(b9,#9)': [],
    'N.C.': [], 'dolce': [], 'C#maj/': [],
  })) {
    assert.deepEqual(harmonyPitches(symbol), notes, symbol)
    if (!notes.length) continue
    for (let i = 1; i < 12; i++) {
      const moved = harmonyPitches(transposeHarmony(symbol, i, !!(i%2)))
      assert.deepEqual(moved.map(n => n%12), notes.map(n => (n+i)%12), symbol)
    }
  }
})

test('play only the chosen staff and voice, stop on N.C. and undo written transposition once', () => {
  const part = {stream: 'clarinet', voice: 1}
  const point = (k,onset,symbol) => ({stream: 'clarinet',box:{k},onset,postMarks:[null,{kind:'harmony',value:symbol}]})
  const events = [
    point(0,0,'D'), {...point(0,0,'Ab'),voice:2}, {...point(0,0,'C7'),stream:'piano'},
    {...point(1,0,'G'),postMarks:[{kind:'text',value:'G'}]}, point(1,128,'N.C.'),
    point(1,256,'Em7'), point(2,0,'A7alt'),
  ]
  assert.deepEqual(harmonyTrack(events,part,2), [
    {measure:0,onset:0,keys:[48,52,55]}, {measure:1,onset:128,keys:[]},
    {measure:1,onset:256,keys:[50,53,57,60]}, {measure:2,onset:0,keys:[]},
  ])
  assert.deepEqual(harmonyTrack(events,null),[])
  assert.deepEqual(harmonyTrack([point(1,NaN,'D')],part),[])
})
