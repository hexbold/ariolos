import {el,t,modal,dismiss} from './ui.js'

export function chooseAccidental(label,alter,suffix,apply){
  const grid=el('div','spellingGrid')
  function choice(value,caption,selected,glyph){
    const button=el('button')
    button.dataset.accidental=value
    if(glyph)button.append(el('strong','',glyph))
    button.append(caption)
    if(selected!=null)button.setAttribute('aria-pressed',String(selected))
    button.onclick=()=>{
      dismiss()
      apply(value)
    }
    return button
  }
  for(const [sign,glyph,de,en] of [
    ['ff','♭♭','Doppel-Be','Double flat'],['f','♭','Be','Flat'],['','♮','Auflösen','Natural'],
    ['s','♯','Kreuz','Sharp'],['ss','𝄪','Doppelkreuz','Double sharp']
  ])grid.append(choice(sign||'natural',t(de,en),alter===sign,glyph))
  const print=el('div','printChoice')
  print.append(choice('auto',t('Automatisch','Automatic'),!suffix),
    choice('force',t('Immer zeigen','Always show'),suffix==='!'),
    choice('cautionary',t('In Klammern','Parentheses'),suffix==='?'))
  const respell=choice('enharmonic',t('Enharmonisch umdeuten','Respell enharmonically'))
  respell.className='respell'
  respell.append(el('kbd','','J'))
  modal(t('Vorzeichen','Accidentals')+' · '+label,[grid,respell,
    el('small','',t('Anzeige an dieser Note','Display on this note')),print],'spellings')
}
