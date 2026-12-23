import {$,el,t,icon,modal,dismiss} from './ui.js'
import {positionContext} from './selection-context.js'
import {signatureValue} from './changes.js'
import {drumKit} from './drum-kit.js'
import {printedRest} from './similar.js'
import {articulationName} from './markings.js'

const dialog=$('modal')
export function closeSelectionMenu(){
  if(dialog.open&&dialog.classList.contains('selectionMenu'))dismiss()
}

function describe({event,head,mark},pitchLabel,markName){
  const pitch=pitchLabel(event.pitches[head])
  const drum=event.drums&&drumKit.find(d=>d.value===event.drums[head])
  if(!mark&&drum)return t(drum.de,drum.en)
  if(!mark)return pitch||t('Pause','Rest')
  const {role,value}=mark
  if(role==='grace')return t('Vorschlag ','Grace note ')+(mark.markIndex+1)+' · '+pitchLabel(value)
  if(role==='articulation')return articulationName(value)||markName(mark)
  const detail=mark.signature?signatureValue(mark):role==='tie'?pitch:
    role==='fingering'?[value,mark.headIndex!=null&&pitch].filter(Boolean).join(' · '):
    ['dynamic','text','harmony'].includes(role)?value:['alternating','tremolo'].includes(role)?'1/'+value:''
  return [markName(mark),detail].filter(Boolean).join(' · ')
}

function symbol({event,mark},noteIcon){
  if(!mark)return (event.drums??event.pitches).length?noteIcon(parseInt(event.duration,10)):icon('rest')
  const {role,operation}=mark
  if(role==='dynamic'&&mark.value)return el('i','dynamicSymbol',mark.value)
  if(role==='fingering')return el('b','objectGlyph',mark.value)
  if(role==='harmony')return el('b','objectGlyph','C⁷')
  if(role==='text')return el('b','objectGlyph','T')
  if(role==='meterChange')return el('b','objectGlyph',event.meter.meter)
  return icon(({tie:'tie',slur:'slur',phraseSlur:'slur',hairpin:operation==='crescendo'?'cresc':'dim',
    barline:'barline',repeat:'repeat',tempo:'clock',rehearsal:'navigate'})[role]||'score')
}

const barLabel=bar=>t('Takt ','Bar ')+bar
const beatLabel=beat=>beat?t('Zählzeit ','Beat ')+beat:''
const voiceLabel=voice=>voice?t('Stimme ','Voice ')+voice:''
const join=parts=>parts.filter(Boolean).join(' · ')

export function positionLabel(item,summary){
  const {part,voice,bar,beat,unit}=positionContext(item,summary)
  const stream=(item.event??item).stream
  const instrument=summary?.parts?.find(p=>p.streams?.includes(stream))
  const staff=instrument?.stream_staves?.[stream]
  let name=part==='melody'?t('Melodie','Melody'):part
  if(instrument?.staves>1&&staff){
    if(instrument.staves===2)name+=staff===1?t(' oben',' upper'):t(' unten',' lower')
    else name+=t(' · Zeile ',' · Staff ')+staff
  }
  const start=join([name,!item.signature&&voiceLabel(voice),barLabel(bar),beatLabel(beat)+(beat&&unit!==4?' (1/'+unit+')':'')])
  if(!item.curve&&item.role!=='pedal')return start
  const end=item.last??(item.role==='tie'?item.event.next:null)
  if(!end)return start
  const target=positionContext(end,summary)
  const finish=join([bar!==target.bar&&barLabel(target.bar),beatLabel(target.beat)])
  return finish?start+' → '+finish:start
}

// The list is temporary. Even during step input nothing is written or
// auditioned while hovering, navigating, cancelling or changing focus.
export function chooseObject({items,x,y,summary,noteIcon,pitchLabel,markName,preview,select}){
  if(!items.length)return
  const origin=items[0].mark||items[0].event,context=positionContext(origin,summary)
  const title=el('div','positionLabel',positionLabel(origin,summary))
  const list=el('div','objectRows')
  const find=el('button','findSimilar')
  const searchable=({mark,event})=>!event.drums&&(mark?mark.editable&&['dynamic','articulation','fingering'].includes(mark.role):!!event.pitches.length||printedRest(event))
  // Crossing rows with the mouse must not change the command under the
  // pointer. The shortcut on a focused row can still refine the target.
  const choice=items.find(searchable)
  if(choice){
    const text=choice.mark?t('Ähnliche Zeichen','Similar markings'):
      printedRest(choice.event)?t('Pausen auswählen','Select rests'):t('Noten auswählen','Select notes')
    find.append(icon('navigate'),text+' · '+describe(choice,pitchLabel,markName),el('kbd','',window.studio.mac?'⌘ F':'Ctrl F'))
    find.onfocus=()=>{title.textContent=positionLabel(choice.mark||choice.event,summary);preview(choice)}
    find.onpointerenter=()=>find.focus({preventScroll:true})
    find.onclick=()=>{dismiss();select(choice,true)}
  }else find.hidden=true
  const buttons=items.map((item,i)=>{
    const {event,mark,head}=item
    const here=positionContext(mark||event,summary)
    const b=el('button')
    b.dataset.kind=mark?.role||((event.drums??event.pitches).length?'note':'rest')
    b.dataset.voice=here.voice
    b.dataset.head=head
    if(mark?.last)b.dataset.start=event.id
    const name=describe(item,pitchLabel,markName)
    const other=here.bar!==context.bar||here.beat!==context.beat
    const end=mark?.role==='pedal'&&mark.last?positionContext(mark.last,summary):null
    const pedalRange=end&&(here.bar===end.bar&&here.beat&&end.beat?
      beatLabel(here.beat)+' → '+end.beat:barLabel(here.bar)+' → '+end.bar)
    const detail=pedalRange||join([here.part!==context.part&&here.part,here.bar!==context.bar&&barLabel(here.bar),
      other&&beatLabel(here.beat),!mark?.signature&&voiceLabel(here.voice)])
    b.title=join([name,positionLabel(mark||event,summary)])
    b.append(symbol(item,noteIcon),el('span','',name),el('small','',detail))
    b.onpointerenter=()=>b.focus({preventScroll:true})
    b.onfocus=()=>{
      title.textContent=positionLabel(mark||event,summary)
      preview(item)
    }
    b.onclick=()=>{dismiss();select(item)}
    b.onkeydown=e=>{
      if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==='f'&&searchable(item)){
        e.preventDefault();dismiss();select(item,true);return
      }
      const to={ArrowUp:(i+items.length-1)%items.length,ArrowDown:(i+1)%items.length,Home:0,End:items.length-1}[e.key]
      if(to==null)return
      e.preventDefault()
      buttons[to].focus()
    }
    list.append(b)
    return b
  })
  const outside=e=>{
    if(e.target!==dialog)return
    const r=dialog.getBoundingClientRect()
    if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)dismiss()
  }
  modal(t('An dieser Stelle','At this position'),[title,list,find],'selectionMenu',()=>{
    dialog.removeEventListener('click',outside)
    window.removeEventListener('resize',closeSelectionMenu)
    dialog.style.removeProperty('left')
    dialog.style.removeProperty('top')
    preview(null)
  })
  buttons[0].focus({preventScroll:true})
  const {width,height}=dialog.getBoundingClientRect()
  const gap=Math.min(138,Math.max(18,Math.max(x,innerWidth-x)-width-12))
  const left=x+width+gap+10<=innerWidth?x+gap:x-gap-width
  dialog.style.left=Math.max(10,Math.min(innerWidth-width-10,left))+'px'
  dialog.style.top=Math.max(10,Math.min(innerHeight-height-10,y-94))+'px'
  dialog.addEventListener('click',outside)
  window.addEventListener('resize',closeSelectionMenu)
}
