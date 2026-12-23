import {el,t,modal,dismiss} from './ui.js'

export function entryTypes(){
  return {
    input:{
      label:t('Eingabe','Input'), title:t('Ersetzen','Replace'), key:'N',
      description:t('Ersetze die Note am Cursor. Zum Verlängern brauchst du freie Pausen.',
        'Write at the cursor. Longer notes need free rests.'),
    },
    insertInput:{
      label:t('Einschub','Insert'), title:t('Einschieben','Insert'), key:'⇧ N',
      description:t('Folgetöne rücken weiter. Pausen am Ende der Passage werden kürzer.',
        'Shift later notes forward. Empty rests at the end absorb the added time.'),
    },
    rhythmInput:{
      label:t('Rhythmus','Rhythm'), key:'⌥ ⇧ R',
      description:t('Jeder Notenwert schreibt sofort auf der Mittellinie. Mit 0 wechselst du zwischen Noten und Pausen. Punkt vor dem Wert drücken.',
        'Each duration writes on the middle line. Press 0 to switch between notes and rests. Choose dots before the duration.'),
    },
    repitchInput:{
      label:t('Tonhöhe','Repitch'), title:t('Nur Tonhöhe','Pitch only'), key:'⌥ ⇧ P',
      description:t('Spiele die Melodie mit der Klaviatur oder A–H ein. Der Rhythmus bleibt erhalten. Der Cursor überspringt Pausen und gebundene Fortsetzungen.',
        'Enter the melody with the piano or A–G. Keep the rhythm and skip rests and tied continuations.'),
    }
  }
}

export function chooseEntry(current,choose){
  const list=el('div','inputChoices')
  for(const [id,{label,title,key,description}] of Object.entries(entryTypes())){
    const button=el('button','choice')
    button.id=id+'Mode'
    button.append(el('strong','',title||label),el('kbd','',key),el('small','',description))
    button.setAttribute('aria-pressed',String(current===id))
    button.onclick=()=>{dismiss();choose(id)}
    list.append(button)
  }
  modal(t('Noteneingabe','Note input'),[list])
  const active=list.querySelector('[aria-pressed=true]')||list.firstChild
  active.focus()
}
