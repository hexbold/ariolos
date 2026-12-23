'use strict'
const test=require('node:test')
const assert=require('node:assert/strict')
const {emptyScore}=require('../templates.cjs')
const {listEvents,editScore}=require('../edit.cjs')
const {appendBar}=require('../append-bar.cjs')
const {engrave,inspect,check,playback}=require('../engine.cjs')
const {starter}=require('../operations.cjs')
const ui=import('../renderer/notation.js')

async function preview(source){
  const [layout,summary,events,{makeIndex}]=await Promise.all([engrave(source),inspect(source),listEvents(source),ui])
  return makeIndex({...layout,summary},events)
}

test('mouse input finds pitch on an empty grand staff, at different zoom levels',async()=>{
  const {byPage,ordered}=await preview(emptyScore('piano','Duo'))
  const {hitTest}=await ui
  assert.equal(ordered.length,2)
  for(const [i,e] of ordered.entries()){
    const a=e.heads[0]
    for(const w of [480,980,2460]){
      const x=a.left+a.width/2
      const result=hitTest(byPage[0],x,e.staff.y+2*e.staff.space,w,w*297/210,true)
      assert.equal(result.event.stream,i?'lower':'upper')
      assert.equal(result.pitch,i?'d':"b'")
      assert.equal(hitTest(byPage[0],x,a.top+a.height/2,w,w*297/210,false).event,e)
    }
  }
})

test('hit-test every single and chord head against the actual Ariolos engraving',async()=>{
  const {hitTest}=await ui
  const idx=await preview(await starter('Duo','example'))
  assert.equal(idx.ordered.length,29)
  for(const e of idx.ordered){
    for(const [i,a] of e.heads.entries()){
      const x=a.left+a.width/2,y=a.top+a.height/2
      const target=hitTest(idx.byPage[e.page],x,y,980,1386,false)
      assert.equal(target.event,e)
      assert.equal(target.head,i)
      assert.equal(hitTest(idx.byPage[e.page],x,y,980,1386,true).pitch,e.pitches[i])
    }
  }
  assert.equal(idx.byID.get('n:upper.1:5').next.id,'n:upper.2:0')
  assert.equal(idx.byID.get('n:lower.4:0').next,undefined)
})

test('natural, key signature and nearest octave for step and chord entry',async()=>{
  const {letterPitch,displayPitch}=await ui
  const g={key:{tonic:{step:'g',alter:0},mode:'major'},clef:'treble'}
  assert.equal(letterPitch('f',g,"g'",false),"fs'")
  assert.equal(letterPitch('c',g,"b'",false),"c''")
  assert.equal(letterPitch('c',g,"e'",true),"c''")
  assert.equal(letterPitch('b',{clef:'bass'},null,false),'b')
  assert.equal(displayPitch("bf'"),'B♭4')
})

test('tie action continues a chord into a rest in another bar and is reversible',async()=>{
  const source=(await appendBar(emptyScore('piano','Test').replace('R1',"<c' e'>1"),{action:'append'})).source
  const change={action:'tie',stream:'upper',bar:'1',index:0,duration:'4'}
  const result=await editScore(source,change)
  assert.equal(result.source,source.replace(">1 }",">1~ }").replace('upper.2 = { R1 }',"upper.2 = { <c' e'>4 r4 r2 }"))
  assert.equal(result.focus.bar,'2')
  assert.deepEqual((await check(result.source)).errors,[])
  assert.ok((await playback(result.source)).midi.length)
  const idx=await preview(result.source)
  assert.equal(idx.ordered[0].tied,true)
  const untied=await editScore(result.source,change)
  assert.equal(untied.source,result.source.replace('~',''))
  await assert.rejects(editScore(source.replace('upper.2 = { R1 }',"upper.2 = { d'1 }"),change),/matching pitches/)
})

test('enter a two-bar phrase including chord, rest, dot, tie and staccato',async()=>{
  let source=(await appendBar(emptyScore('piano','Etude'),{action:'append'})).source
  const steps=[
    [1,0,'input',"c'"],[1,0,'add',"e'"],[1,0,'add',"g'"],[1,1,'input',"a'",'8'],
    [1,2,'input','r','8'],[1,3,'input',"b'",'4.'],[1,4,'input',"c''",'8'],
    [2,0,'input',"d''"],[2,0,'tie'],[2,2,'input',"e''"],[2,3,'input',"f''"],
    [2,2,'transpose'],[2,2,'duration',null,'8'],[2,2,'articulation']]
  for(const [bar,index,action,pitch,duration='4'] of steps){
    source=(await editScore(source,{stream:'upper',bar:String(bar),index,action,pitch,duration,semitones:1,value:'-.'})).source
    assert.deepEqual((await check(source)).errors,[])
  }
  assert.ok(source.includes("<c' e' g'>4 a'8 r8 b'4. c''8"))
  assert.ok(source.includes("d''4~ d''4 f''8-. r8 f''4"))
  assert.equal((await preview(source)).ordered.length,12)
})

test('88 absolute piano keys preserve pitch, including enharmonic choices and German H',async()=>{
  const {pianoPitch,unpack}=await ui
  const flats={tonic:{step:'f',alter:0},mode:'major'}
  for(let n=21;n<=108;n++){
    assert.equal(unpack(pianoPitch(n)).midi,n)
    assert.equal(unpack(pianoPitch(n,flats)).midi,n)
  }
  assert.equal(pianoPitch(70,flats),"bf'")
  assert.equal(pianoPitch(71),"b'")
  assert.equal(pianoPitch(61),"cs'")
  assert.throws(()=>pianoPitch(109))
})
test('engraved curves, dynamics and articulations win clicks independently from their attached note',async()=>{
  const {hitObject,phraseBetween,acceptsMark,dropTarget,transposeByDrag}=await ui
  const source=emptyScore('piano','Objects').replace('R1',"d'4~\\p d'4(\\< f'8-. r8 a'4)\\!")
  const idx=await preview(source)
  const [a,b,c,rest,d,lower]=idx.ordered
  assert.deepEqual(phraseBetween(d,b).map(e=>e.index),[1,2,3,4])
  assert.equal(phraseBetween(b,lower).length,0)
  assert.equal(transposeByDrag(a,0,1),"e'")
  const marks=idx.marks[0]
  assert.deepEqual(marks.map(m=>m.role).sort(),['articulation','barline','barline','clef','clef','dynamic','hairpin','meterChange','meterChange','slur','tempo','tie'])
  for(const w of [480,980,2400]){
    const h=w*297/210
    for(const mark of marks){
      const {anchor:r,curve}=mark
      assert.ok(mark.editable,mark.role)
      if(['tie','slur'].includes(mark.role))assert.ok(curve?.length)
      const [x,y]=curve?curve[16]:[r.left+r.width/2,r.top+r.height/2]
      assert.equal(hitObject(idx,0,x,y,w,h)?.mark?.role,mark.role)
      if(mark.role==='hairpin'||mark.role==='slur'){
        assert.equal(mark.last.id,d.id)
        assert.ok(acceptsMark(mark,c))
        assert.equal(acceptsMark(mark,rest),mark.role==='hairpin')
        assert.ok(!acceptsMark(mark,lower))
        const p=c.heads[0]
        assert.equal(dropTarget(mark,idx.ordered,p.left+p.width/2,p.top,w,h)?.id,c.id)
      }
    }
    for(const e of idx.ordered){
      const r=e.heads[0],click=hitObject(idx,0,r.left+r.width/2,r.top+r.height/2,w,h)
      assert.equal(click?.event.id,e.id)
      assert.equal(click.mark,undefined)
    }
  }
})

test('a hairpin accepts rests at either edge, a slur requires notes and both reject another staff',async()=>{
  const {dropTarget,acceptsMark}=await ui
  const source=emptyScore('piano','Edges').replace('R1',"c'8\\p d'8(\\< e'8 r8 g'8)\\! a'8 b'4").replace('R1','c8 d8 e8 f8 g8 a8 b4')
  const idx=await preview(source)
  const events=idx.byPage[0]
  const [a,b,c,rest,d,e]=events.filter(n=>n.stream==='upper')
  const other=events.find(n=>n.stream==='lower'&&n.index===2)
  for(const role of ['slur','hairpin']){
    const m=idx.marks[0].find(mark=>mark.role===role)
    assert.ok(m.last===d&&m.event===b)
    for(const width of [480,980,2400]){
      function drop(event,edge){
        const p=event.heads[0]
        return dropTarget(m,events,p.left+p.width/2,p.top+p.height/2,width,width*297/210,edge)
      }
      assert.equal(drop(a,'start')?.id,a.id)
      assert.equal(drop(c,'start')?.id,c.id)
      assert.equal(drop(e,'end')?.id,e.id)
      for(const [event,edge] of [[a,'end'],[b,'start'],[d,'start'],[e,'start'],[rest,'start'],[rest,'end'],[other,'end']]){
        if(event===rest&&role==='hairpin')assert.equal(drop(event,edge)?.id,event.id)
        else assert.ok(!drop(event,edge))
      }
    }
  }
  const p=idx.marks[0].find(m=>m.role==='dynamic')
  assert.ok(!acceptsMark(p,c))
  assert.ok(acceptsMark(p,e))
})

test('a multi-system slur keeps each engraved arc clickable and keeps one selection after a move',async()=>{
  const {hitObject,restoredMark}=await ui
  const seq=Array.from({length:16},(_,i)=>'melody.'+(i+1))
  const source=emptyScore('empty','Example')
    .replace('melody.1 = { R1 }',seq.map((m,i)=>m+" = { c'4"+(i===0?'(\\<':'')+" d'4 e'4 f'4"+(i===seq.length-1?')\\!':'')+" }").join('\n'))
    .replace('\\melody.1 |',seq.map(m=>'\\'+m+' |').join(' '))
  const idx=await preview(source)
  const first=idx.ordered[0],last=idx.ordered.at(-1)
  assert.ok(first.staff.y<last.staff.y)
  const slur=idx.marks[0].find(m=>m.role==='slur')
  assert.ok(slur.segments.length>1)
  for(const segment of slur.segments){
    const [x,y]=segment.curve[16]
    assert.ok(hitObject(idx,segment.page,x,y,1150,1625)?.mark===segment)
  }
  const request={stream:first.stream,bar:'1',index:0,action:'range',operation:'slur',end:{bar:'16',index:3},moveStart:{bar:'1',index:1}}
  const changed=await preview((await editScore(source,request)).source)
  const restored=restoredMark(changed,changed.ordered[1],slur.segments.at(-1),request)
  assert.ok(restored.segments.length>1&&restored.event===changed.ordered[1])
})

test('multiple marks on one pitch select their exact slots after re-engraving',async()=>{
  const {restoredMark}=await ui
  const source=emptyScore('empty','Slots').replace('R1',"c'4\\trill-2-.^>\\p\\ff d'4 e'2")
  const idx=await preview(source)
  const slot=(i)=>idx.marks[0].find(m=>m.markIndex===i)
  assert.equal(slot(0).editable,true)
  assert.equal(slot(0).value,'\\trill')
  assert.equal(slot(1).role,'fingering')
  assert.equal(slot(1).value,'2')
  assert.equal(slot(2).value,'-.')
  assert.equal(slot(3).value,'->')
  assert.equal(slot(5).value,'ff')
  const change={action:'dynamic',value:'mf',markIndex:5,bar:'1',stream:'melody',index:0}
  const changed=await preview((await editScore(source,change)).source)
  assert.equal(restoredMark(changed,changed.ordered[0],slot(5),change).value,'mf')
  assert.ok(!restoredMark(changed,changed.ordered[0],slot(5),{...change,value:''}))
})

test('clefs, multi-symbol keys and named tempo changes map to one staff and bar at any zoom',async()=>{
  const {hitObject,movableMark}=await ui
  const source=emptyScore('empty','Wechsel')
    .replace('melody.1 = { R1 }',"melody.1 = { c'4 d'4 \\clef bass e4 \\clef alto f4 }\nmelody.2 = { g4 f4 e4 d4 }\nmelody.3 = { R1 }")
    .replace('\\melody.1 |','\\melody.1 | \\tempo "Allegro" 4. = 120 \\key bf \\major \\melody.2 | \\clef treble \\key c \\major \\melody.3 |')
  const idx=await preview(source)
  const expected={
    'm:1/clef@0':'1:0','m:1/clef@0.0':'1:2','m:1/clef@0.1':'1:3','m:1/tempo':'1:0','m:1/time':'1:0',
    'm:2/tempo':'2:0','m:2/key@0':'2:0','m:3/clef@0':'3:0','m:3/key@0':'3:0',
    'm:1/bar':'1:0','m:2/bar':'2:0','m:3/bar':'3:0',
  }
  assert.equal(idx.marks[0].length,Object.keys(expected).length)
  for(const mark of idx.marks[0]){
    const a=mark.anchor
    assert.equal(mark.event.id,'n:melody.'+expected[a.a],a.a)
    assert.equal(mark.removable,!['m:1/clef@0','m:1/time','m:1/bar','m:2/bar'].includes(a.a))
    assert.ok(!movableMark(mark))
    for(const w of [480,980,2400]){
      const hit=hitObject(idx,0,a.left+a.width/2,a.top+a.height/2,w,w*297/210)
      assert.equal(hit?.mark?.anchor.a,a.a)
    }
  }
  const key=idx.marks[0].find(m=>m.anchor.a==='m:2/key@0')
  assert.deepEqual(key.event.keyChange,{key:'bf',mode:'major'})
  assert.equal(key.event.tempo.bpm,120)
  const unprinted=source.replace("c'4 d'4","c'4 \\clef treble d'4")
  const repeated=await preview(unprinted)
  assert.equal(repeated.marks[0].find(m=>m.anchor.a==='m:1/clef@0.0')?.event.index,2)
  assert.equal(repeated.marks[0].find(m=>m.anchor.a==='m:1/clef@0.1')?.event.index,3)
})

test('the same key on two staves retains the clicked staff and suppresses accidental dragging',async()=>{
  const {hitObject,acceptsMark}=await ui
  const initial=await starter('Tonart','example')
  const change={action:'keyChange',stream:'upper',bar:'2',index:0,key:'fs',mode:'major'}
  const idx=await preview((await editScore(initial,change)).source)
  const keys=idx.marks.flat().filter(m=>m.role==='keyChange')
  assert.equal(keys.length,2)
  for(const mark of keys){
    const a=mark.anchor
    assert.equal(mark.event.stream,a.a.endsWith('@0')?'upper':'lower')
    assert.equal(acceptsMark(mark,mark.event.next),false)
    for(const f of [.1,.5,.9]){
      const clicked=hitObject(idx,mark.page,a.left+f*a.width,a.top+.5*a.height,1200,1697)
      assert.equal(clicked?.mark?.anchor.a,a.a)
    }
  }
})

test('mouse pitch at a printed note agrees with the active octave and every pitched clef',async()=>{
  const {hitTest}=await ui
  for(const clef of ['treble','bass','alto','tenor','soprano','mezzosoprano','baritone','varbaritone',
    'subbass','french','treble_8','treble^8','bass_8','bass^8']){
    const c=clef.startsWith('treble')||clef==='french'?"c''":"c'"
    const pitch=clef.endsWith('_8')?c.slice(0,-1):clef.endsWith('^8')?c+"'":c
    const source=emptyScore('empty','Clef').replace('treble','"'+clef+'"').replace('R1',pitch+'1')
    const {ordered}=await preview(source)
    const head=ordered[0].heads[0]
    const hit=hitTest(ordered,head.left+head.width/2,head.top+head.height/2,960,1358,true)
    assert.equal(hit?.pitch,pitch,clef)
  }
})

test('independent slurs and playing lines follow their own start and end, including a pedal release on a rest',async()=>{
  const {hitObject,acceptsMark,restoredMark}=await ui
  const source=emptyScore('empty','Linien').replace('R1',"c'4\\sustainOn\\((\\startTrillSpan d'4) r4\\sustainOff f'4\\)\\stopTrillSpan")
  const idx=await preview(source)
  const [a,b,r,d]=idx.ordered,find=role=>idx.marks[0].find(m=>m.role===role)
  for(const [role,last] of [['slur',b],['phraseSlur',d],['pedal',r],['trillSpan',d]]){
    const m=find(role)
    assert.ok(m?.editable&&m.event===a&&m.last===last,role)
    for(const segment of m.segments){
      const p=segment.anchor
      const [x,y]=segment.curve?.[16]||[p.left+p.width/2,p.top+p.height/2]
      assert.equal(hitObject(idx,0,x,y,1450,2050)?.mark?.role,role)
    }
  }
  assert.equal(find('pedal').segments.length,2)
  assert.ok(acceptsMark(find('pedal'),d))
  assert.ok(!acceptsMark(find('trillSpan'),r))
  assert.ok(acceptsMark(find('trillSpan'),b))
  const request={stream:'melody',bar:'1',index:0,action:'range',operation:'phraseSlur',
    end:{bar:'1',index:3},moveStart:{bar:'1',index:1}}
  const shifted=await editScore(source,request)
  const changed=await preview(shifted.source)
  assert.ok(restoredMark(changed,changed.ordered[1],find('phraseSlur'),request)?.last===changed.ordered[3])
  assert.ok(changed.marks[0].find(m=>m.role==='slur')?.last===changed.ordered[1])
  const removed=await editScore(shifted.source,{...request,index:1,moveStart:undefined})
  assert.equal(removed.source,source.replace('\\(','').replace('\\)',''))
})

test('individual music signs use the engraved slot, including glissando and a breath after a trill',async()=>{
  const {hitObject,movableMark}=await ui
  const source=emptyScore('empty','Spielweisen').replace('R1',"<c' e' g'>4:32\\arpeggio\\laissezVibrer f'4\\glissando c''4\\trill \\breathe a'4 \\caesura")
  const idx=await preview(source)
  for(const [role,index,slot] of [['tremolo',0,0],['arpeggio',0,1],['laissezVibrer',0,2],
      ['glissando',1,0],['breath',2,1],['breath',3,0]]){
    const m=idx.marks[0].find(m=>m.role===role&&m.event.index===index)
    assert.ok(m?.editable&&m.markIndex===slot,role)
    assert.ok(!movableMark(m))
    const p=m.anchor
    for(const w of [740,1600]){
      const hit=hitObject(idx,0,p.left+p.width/2,p.top+p.height/2,w,w*297/210)
      assert.equal(hit?.mark?.role,role)
    }
  }
})

test('grace heads and principal notes have separate engraved anchors but one rhythmic position',async()=>{
  const {hitObject}=await ui
  const idx=await preview(emptyScore('empty','Vorschläge').replace('R1',
    "\\acciaccatura { c'16 d'16 } e'4\\p( f'4) \\grace { g'8 } a'4\\f b'4"))
  assert.deepEqual(idx.ordered.map(e=>[e.index,e.heads[0].a]),[2,3,5,6].map((n,i)=>[i,'n:melody.1:'+n+'/h0']))
  assert.ok(idx.ordered[0].next===idx.ordered[1])
  const marks=idx.marks.flat()
  const tiny=marks.filter(m=>m.role==='grace')
  assert.deepEqual(tiny.map(m=>[m.event.index,m.markIndex,m.value]),[[0,0,"c'"],[0,1,"d'"],[2,0,"g'"]])
  for(const m of tiny){
    const p=m.anchor
    const hit=hitObject(idx,0,p.left+p.width/2,p.top+p.height/2,1200,1697)
    assert.ok(hit.mark===m)
  }
  assert.ok(marks.find(m=>m.role==='slur')?.last===idx.ordered[1])
  assert.deepEqual(marks.filter(m=>m.role==='dynamic').map(m=>[m.event.index,m.value]),[[0,'p'],[2,'f']])
})

test('lyrics respect skips and melismas, remain clickable and do not silently move to other notes',async()=>{
  const {hitObject}=await ui
  const score=emptyScore('empty','Strophen').replace('R1',"r8 c'8 d'4 e'4 f'4")
  const selection={stream:'melody',bar:'1',index:1}
  const {source}=await editScore(score,{...selection,action:'lyrics',verse:1,text:'Hal -- lo __ _ Welt!'})
  const idx=await preview(source)
  assert.ok(idx.ordered[0].clefChange)
  const printed=idx.marks.flat().filter(m=>m.role==='lyric'&&m.segments[0]===m)
  assert.deepEqual(printed.map(m=>[m.event.index,m.value]),[[1,'Hal'],[2,'lo'],[4,'Welt!']])
  for(const sign of printed){
    for(const segment of sign.segments){
      const p=segment.anchor
      const hit=hitObject(idx,0,p.left+p.width/2,p.top+p.height/2,1200,1697)
      assert.ok(hit.mark?.segments===sign.segments)
    }
  }
  for(const change of [{action:'input',pitch:"c'",index:0,duration:'8'},{action:'delete'},
    {action:'range',operation:'slur',end:{bar:'1',index:2}},{action:'addVoice'}])
    await assert.rejects(editScore(source,{...selection,...change}),/would shift the lyrics/)
  const repitched=await editScore(source,{...selection,action:'pitch',pitch:"a'"})
  const appended=await appendBar(repitched.source,{action:'append'})
  const more=await preview(appended.source)
  assert.equal(more.ordered.at(-1).bar,'2')
  assert.deepEqual(more.ordered[1].pitches,["a'"])
  assert.equal(more.ordered[1].lyrics.verses[0].items[0].value,'Hal')
})
