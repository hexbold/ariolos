import {el,t,modal,dismiss,icon} from './ui.js'
import {unpack} from './notation.js'
import {valueTicks} from './entry-grid.js'

const partial=e=>e?.headMarks.some(h=>h.tied)
const unique=e=>new Set(e.pitches.map(p=>unpack(p).midi)).size===e.pitches.length
const samePart=(a,b)=>a&&b&&!!a.voiceCount===!!b.voiceCount&&!b.grace

// Only offer "whole tie" when the complete pitch set continues in this
// voice. The CLI also checks every source token before writing.
export function wholeChain(event){
  if(!event?.pitches.length||partial(event.prev))return []
  let first=event
  while(first.prev?.tied)first=first.prev
  if(partial(first.prev))return []
  const notes=[]
  for(let e=first;e;e=e.next){
    if(partial(e)||!unique(e)||e.pitches.length!==event.pitches.length||
      e.pitches.some(p=>!event.pitches.includes(p)))return []
    notes.push(e)
    if(!e.tied)break
    if(!samePart(e,e.next))return []
  }
  return notes
}

export function commonHeads(event){
  const next=event.next
  if(!samePart(event,next)||!unique(event)||!unique(next))return []
  return event.pitches.flatMap((pitch,h)=>next.pitches.includes(pitch)?[h]:[])
}

function fraction(amount){
  let base=512
  while(base>1&&amount%2===0){amount/=2;base/=2}
  return amount+'/'+base
}

export function tieDialog({event,head,values,labels,noteIcon,pitchLabel,apply}){
  const parts=wholeChain(event),first=parts[0]||event,last=parts.at(-1)||event
  const allowed=parts.length&&!parts.some(e=>e.tuplet)
  const title=first.bar===last.bar?t('Takt ','Bar ')+first.bar:t('Takte ','Bars ')+first.bar+'–'+last.bar
  const line=el('div','tieSummary')
  line.append(el('strong','',event.pitches.map(pitchLabel).join(' · ')),el('span','',title))
  const nodes=[line]
  const send=(change,at=event,h=head)=>{dismiss();apply(change,at,h)}

  // A continuation can also be the last note. In that case the relevant
  // arcs start at the preceding chord, which may have a different head order.
  const source=!event.tied&&!partial(event)&&(event.prev?.tied||partial(event.prev))?event.prev:event
  const matches=commonHeads(source)
  if(matches.length){
    const row=el('div','tieMembers')
    const connected=h=>source.tied||source.headMarks[h].tied
    const complete=matches.every(connected)
    const caption=complete?t('Alle lösen','Untie all'):t('Gemeinsame Töne binden','Tie common tones')
    for(const h of matches){
      const label=pitchLabel(source.pitches[h])
      const b=el('button','',label)
      b.dataset.tieHead=h
      b.prepend(icon('tie'))
      b.setAttribute('aria-pressed',String(connected(h)))
      b.title=label+(connected(h)?t(' lösen',' · Untie'):t(' binden',' · Tie'))
      b.onclick=()=>send({action:source.chord?'headTie':'commonTies'},source,h)
      row.append(b)
    }
    if(matches.length>1){
      const b=el('button','tieAll',caption)
      b.onclick=()=>send({action:'commonTies'},source,matches[0])
      row.append(b)
    }
    const label=source===event?t('Zur nächsten Note','To next note'):t('Von der vorigen Note','From previous note')
    nodes.push(el('strong','',label),row)
  }
  if(allowed){
    const total=parts.reduce((sum,e)=>sum+valueTicks(e.duration),0)
    const initial=values.flatMap(base=>['','.','..'].map(d=>base+d)).find(v=>valueTicks(v)===total)
    let base=initial?.split('.')[0]||'',dots=initial?initial.length-base.length:0
    const box=el('div','tieLengths'),grid=el('div','tieChoices'),dotGroup=el('div','tieDots')
    const number=el('output'),summary=el('div','tieLengthSummary')
    number.setAttribute('aria-live','polite')
    summary.append(el('strong','',t('Gesamtdauer','Total duration')),number)
    const submit=el('button','primary',t('Dauer ändern','Change duration'))
    const update=()=>{
      const amount=base?valueTicks(base+'.'.repeat(dots)):total
      number.textContent=fraction(total)+(amount!==total?' → '+fraction(amount):'')
      for(const b of grid.children)b.setAttribute('aria-pressed',String(b.dataset.base===base))
      for(const b of dotGroup.children)b.setAttribute('aria-pressed',String(+b.dataset.dots===dots))
      submit.disabled=amount===total
    }
    for(const [i,value] of values.entries()){
      const b=el('button')
      b.dataset.base=value
      b.title=labels[i]
      b.setAttribute('aria-label',b.title)
      b.append(noteIcon(+value),el('span','','1/'+value))
      b.onclick=()=>{base=value;update()}
      grid.append(b)
    }
    for(const [i,label] of [t('Ohne Punkt','No dots'),t('Punktiert','Dotted'),t('Doppelt punktiert','Double dotted')].entries()){
      const b=el('button','',label)
      b.dataset.dots=i
      b.onclick=()=>{dots=i;update()}
      dotGroup.append(b)
    }
    const hint=t('Bei Bedarf bindet Ariolos über den Taktstrich. Verlängern geht nur in freie Pausen.',
      'Ariolos ties across barlines as needed. Only empty rests can be used to extend a note.')
    box.append(summary,grid,dotGroup,el('div','tieHint',hint))
    nodes.push(box,submit)
    submit.onclick=()=>send({action:'tiedDuration',duration:base+'.'.repeat(dots)})
    update()
  }else{
    nodes.push(el('div','tieHint',t('Die Gesamtdauer lässt sich nur für durchgehend gleiche Töne außerhalb von Triolen und anderen Teilungen ändern.',
      'Total duration requires the same pitches throughout the tie and is unavailable inside tuplets.')))
  }
  modal(t('Haltebögen und Dauer','Ties and duration'),nodes,'tieDialog')
}
