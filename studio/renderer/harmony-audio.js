import {el,t,icon} from './ui.js'
import {harmonyPitches} from './harmony.js'
import {guitarShapes,guitarPitches} from './guitar-shapes.js'

// Guitar grips are a listening aid in the dialog; the score never stores them.
function grip(shape){
  const element=(tag,attrs)=>{
    const node=document.createElementNS('http://www.w3.org/2000/svg',tag)
    for(const [key,val] of Object.entries(attrs))node.setAttribute(key,val)
    return node
  }
  const label=shape.map(f=>f<0?'×':f).join(' ')
  const svg=element('svg',{viewBox:'0 0 147 115',role:'img','aria-label':label})
  const first=Math.max(...shape)>4?Math.min(...shape.filter(f=>f>0)):1
  const lines=[]
  for(let i=0;i<5;i++)lines.push('M25 '+(21+i*21)+' h100')
  for(let i=0;i<6;i++)lines.push('M'+(25+i*20)+' 21 v84')
  svg.append(element('path',{d:lines.join(' '),stroke:'currentColor','stroke-width':1,opacity:.6}))
  if(first===1)svg.append(element('path',{d:'M25 21 H125',stroke:'currentColor','stroke-width':3}))
  else{
    const number=element('text',{x:18,y:36,'text-anchor':'end',stroke:'none',fill:'currentColor','font-size':12})
    number.textContent=first
    svg.append(number)
  }
  shape.forEach((f,i)=>{
    const x=25+i*20
    if(f<0)svg.append(element('path',{d:'M'+(x-3)+' 6 l6 6 m0 -6 l-6 6'}))
    else if(!f)svg.append(element('circle',{cx:x,cy:9,r:3.6}))
    else svg.append(element('circle',{cx:x,cy:31.5+(f-first)*21,r:6,fill:'var(--deep)',stroke:'none'}))
  })
  return svg
}

export function listeningTools({button,field,shift,listen,backing,reposition}){
  let keys=[],choice=0
  const row=el('div','harmonyListen')
  const diagram=el('div','harmonyDiagram')
  diagram.id='harmonyDiagram'
  diagram.hidden=true
  function play(){
    if(keys.length)listen(keys,0)
    field.focus()
  }
  const hear=button('Hear',t('Hören','Listen'),t('Akkord vorhören · ⌥ Leertaste','Hear chord · Alt Space'),play)
  hear.prepend(icon('volume'))
  const guitar=button('Guitar',t('Griffbild','Guitar'),t('Gitarrengriffe ansehen','Show guitar shapes'),()=>{
    diagram.hidden=!diagram.hidden
    guitar.setAttribute('aria-expanded',String(!diagram.hidden))
    render()
    reposition()
    field.focus()
  })
  guitar.setAttribute('aria-controls',diagram.id)
  guitar.setAttribute('aria-expanded','false')
  const toggle=el('label'),check=el('input')
  check.type='checkbox'
  check.id='harmonyBacking'
  check.checked=backing.active
  check.onchange=()=>{backing.choose(check.checked);field.focus()}
  toggle.title=t('Akkorde dieser Stimme bei der Wiedergabe mitspielen. Gilt nur für die offene Partitur.',
    'Play this voice’s chord symbols during playback. Applies to this open score only.')
  toggle.append(check,el('span','',t('Mitspielen','Play along')))
  row.append(hear,guitar,toggle)

  function render(){
    diagram.replaceChildren()
    if(diagram.hidden)return
    const shapes=guitarShapes(keys)
    if(!shapes.length){
      diagram.append(el('small','',keys.length?t('Kein vollständiger Griff bis Bund 12.','No complete shape through fret 12.'):
        t('Gib ein eindeutiges Akkordsymbol ein.','Enter an unambiguous chord symbol.')))
      return
    }
    const show=n=>{choice=n;render();field.focus()}
    const prev=button('GripPrev','←',t('Voriger Griff','Previous grip'),()=>show(choice-1))
    const next=button('GripNext','→',t('Nächster Griff','Next grip'),()=>show(choice+1))
    prev.disabled=!choice
    next.disabled=choice===shapes.length-1
    const shape=shapes[choice]
    const hearGrip=button('Strum',t('Griff hören','Hear shape'),t('Den gewählten Griff vorhören','Play this shape'),()=>{
      listen(guitarPitches(shape),24)
      field.focus()
    })
    hearGrip.prepend(icon('volume'))
    const text=el('div','gripOptions'),nav=el('div','gripChoice')
    nav.append(prev,el('span','',choice+1+' / '+shapes.length),next)
    text.append(el('small','',t('Gitarre · klingend','Guitar · concert pitch')),nav,hearGrip)
    diagram.append(grip(shape),text)
  }
  return {row,diagram,play,unvoiced:()=>!keys.length,update(symbol){
    keys=harmonyPitches(symbol).map(key=>key-shift)
    hear.disabled=!keys.length
    choice=0
    render()
  }}
}
