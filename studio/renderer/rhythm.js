import {$,el,t,modal,dismiss} from './ui.js'

const ratios=[0,0,3,2,3,4,4,4,6,8]
const shortcut=window.studio.mac?'⌘':'Ctrl+'
const names=[
  [],[],['Duole','Duplet'],['Triole','Triplet'],['Quartole','Quadruplet'],['Quintole','Quintuplet'],
  ['Sextole','Sextuplet'],['Septole','Septuplet'],['Oktole','Octuplet'],['Nonole','Nonuplet']
]
export const divisionName=group=>group&&ratios[group.actual]===group.normal?
  t(...names[group.actual]):t('Teilung','Tuplet')
export const divisionChange=(duration,actual=3,normal=ratios[actual])=>({action:'tuplet',actual,normal,duration})

export function rhythmControls({tool,selected,point,available,object,range}){
  const group=point?.tuplet
  const button=tool('tuplet')
  button.disabled=tool('division').disabled=!available||object||!point
  $('tupletNumber').textContent=group?.actual||'3'
  button.setAttribute('aria-pressed',String(!!group))
  button.title=group?divisionName(group)+t(' auswählen',' · Select'):t('Triole','Triplet')+' · '+shortcut+'3'
  button.setAttribute('aria-label',button.title)
  tool('division').disabled||=!!group
  const select=$('voice')
  const count=selected?.voiceCount||1
  const voice=selected?.voice||1
  const phrase=range.length>1,withinBar=phrase&&range[0].bar===range.at(-1).bar
  const options=Array.from({length:count},(_,i)=>new Option(t('Stimme ','Voice ')+(i+1),String(i+1)))
  if(phrase)for(const option of options)option.disabled=true
  const next=t('+ Stimme ','+ Voice ')+(count+1)
  const limited=selected?.voiceLimited||selected?.tupletGraces
  if(!limited&&count<4&&!phrase)options.push(new Option(next,'addVoice'))
  if(!limited&&count<4&&(!phrase||withinBar))options.push(new Option(next+
    (phrase?t(' · Nur Auswahl',' · Selection only'):t(' · Nur dieser Einsatz',' · This event only')),'partialVoice'))
  if(!limited)options.push(new Option(t('Verschieben oder tauschen …','Move or exchange…'),'transfer'))
  if(!limited&&count>1&&!phrase)options.push(new Option(t('Leere Stimme '+count+' entfernen','Remove empty voice '+count),'removeVoice'))
  select.replaceChildren(...options)
  select.value=String(voice)
  select.classList.toggle('multiple',count>1)
  select.disabled=!available||(object&&!phrase)||(limited&&(count===1||phrase))
}

export function chooseDivision(duration,apply){
  const values=el('select')
  const label=el('label','',t('Gesamtdauer','Total duration'))
  label.append(values)
  for(const base of [1,2,4,8,16,32,64,128]){
    for(const dot of ['','.','..']){
      const value=base+dot
      values.add(new Option('1/'+base+dot.replaceAll('.','·'),value))
    }
  }
  values.value=duration
  const row=el('div','ratioControls')
  row.append(label)
  const grid=el('div','ratioGrid')
  const submit=(a,b)=>{
    const change=divisionChange(values.value,a,b)
    dismiss()
    apply(change)
  }
  const presets=[]
  for(let actual=2;actual<=9;actual++){
    const normal=ratios[actual]
    const b=el('button')
    b.append(el('strong','',actual+':'+normal),divisionName({actual,normal}),el('kbd','',shortcut+actual))
    b.onclick=()=>submit(actual,normal)
    presets.push({b,normal})
    grid.append(b)
  }
  const custom=el('div','ratioControls')
  function number(title,value){
    const label=el('label','',title),field=el('input')
    field.type='number'
    field.min=value===3?'2':'1'
    field.max='128'
    field.value=String(value)
    field.required=true
    label.append(field)
    custom.append(label)
    return field
  }
  const a=number(t('Teile','Notes'),3),b=number(t('statt','in place of'),2)
  const create=el('button','primary',t('Teilen','Create'))
  create.onclick=()=>submit(a.valueAsNumber,b.valueAsNumber)
  custom.append(create)
  const hint=el('small')
  // Show possible written values here. The CLI also checks available music.
  const length=v=>[1,1.5,1.75][v.split('.').length-1]/parseInt(v,10)
  const fits=n=>Array.from(values.options).some(o=>length(o.value)*n===length(values.value))
  function refresh(){
    for(const {b,normal} of presets)b.disabled=!fits(normal)
    create.disabled=!a.validity.valid||!b.validity.valid||a.value===b.value||!fits(b.valueAsNumber)
    hint.textContent=t('Für Duolen, Quartolen und Oktolen wähle einen punktierten Wert. Der erste Ton bleibt erhalten.',
      'Use a dotted duration for duplets, quadruplets and octuplets. The first note is retained.')
  }
  values.onchange=a.oninput=b.oninput=refresh
  refresh()
  modal(t('Rhythmus teilen','Create a tuplet'),[row,grid,hint,custom],'divisions')
  values.focus()
}
