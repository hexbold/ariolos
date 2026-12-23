import {$,el,t,modal,dismiss,toast,busy,changeIcon,icon} from './ui.js'
import {select} from './score.js'
import {editTrail,editedMark} from './edit-trail.js'
import {asDisplayed,writtenInterval} from './written.js'
import {harmonyTrack} from './harmony.js'
import {restList} from './rest-list.js'
import {chooseEntry,entryTypes} from './entry-modes.js'
import {repitchPoint,rhythmPitch} from './step-pitch.js'
import {editSource} from './source.js'
import {makeIndex,eventID,unpack,displayPitch,hitObject,objectsAt,objectsFor,ambiguousLines,sharedTransition,letterPitch,pianoPitch,midiPitch,phraseBetween,acceptsMark,movableMark,restoredMark,voiceAt,oppositeSide,fingerDestination} from './notation.js'
import {chooseObject,positionLabel,closeSelectionMenu} from './selection-menu.js'
import {chooseMarking,chooseLines,alternatingValues,articulationOptions,articulationName,editStaffText,chooseBeams,beamable} from './markings.js'
import {rhythmControls,chooseDivision,divisionChange,divisionName} from './rhythm.js'
import {chooseAccidental} from './spelling.js'
import {chooseGraces} from './graces.js'
import {restGrid,nearestStart,carriedTo} from './entry-grid.js'
import {wholeChain,commonHeads,tieDialog} from './ties.js'
import {harmonyDialog} from './harmony-dialog.js'
import {chooseLyrics} from './lyrics.js'
import {drumKit} from './drum-kit.js'
import {initDrums,updateDrums,heldDrum} from './drum-pads.js'
import {initPiano,updatePiano,heldKey} from './piano.js'
import {midiInput} from './midi-input.js'
import {chooseEnsemble} from './ensemble-dialog.js'
import {instrumentCatalog} from './instrument-catalog.js'
import {openSettings} from './settings.js'
import {bindCredits} from './credits.js'
import {changeDialog,changeName,signatureValue,removal,meterScope,rebarLimit} from './changes.js'
import {showRebarPreview,showPassagePreview,showBarPreview,showEnsemblePreview} from './rebar-preview.js'
import {barGrid,barPitches} from './bar-selection.js'
import {staffStep,atBeat} from './staff-navigation.js'
import {barName,rangeLabel,drawBars,selectBars,filterNotes,insertBars,hoverBar,draftBars} from './measure-range.js'
import {passageDialog,transposeBarsDialog,exchangeLabel} from './passages.js'
import {voiceMapDialog} from './voice-map.js'
import {arrangeStavesDialog} from './arrange-staves.js'
import {rehearsalStep} from './rehearsal-target.js'
import {chooseSimilar,restName} from './similar-dialog.js'
import {relatedMarks,markingValue,printedRest} from './similar.js'
import {togglePick,pickSpan,pickChange,checkedRests} from './pick-list.js'
import {barActions,pickupDialog} from './measures.js'
import {barlineDialog,repeatDialog} from './form.js'
import {markBox,clearMarkTrace,showSelection,bindDrag,cancelDrag,dragging,wasDrag} from './gestures.js'

const api=window.studio, pages=$('pages'), strip=$('editStrip')
const ring=el('div','noteRing'), caret=el('div','noteCaret'), hover=el('div','noteHover')
const tool=id=>strip.querySelector('[data-tool="'+id+'"]')
const pct=x=>(x*100)+'%'
const press=(node,on)=>node.setAttribute('aria-pressed',String(!!on))
const values=['1','2','4','8','16','32','64','128']
const digits=['1','2','3','4','5','0']
let fingers=false,fingerScope,descending=false
let grid,block,barHover
let picks=[]
const pickHighlights=[]
let harmonyStaff,listenToChord
let entryMode='input',rhythmRest=false,rhythmDots='',staffAim
const inserting=()=>entryMode==='insertInput'
const repitching=()=>entryMode==='repitchInput'
const rhythmOnly=()=>entryMode==='rhythmInput'
const entryState=()=>({advance,duration,entryMode,rhythmRest,rhythmDots})
let chainScope=false
let mark,anchor,clipboard,extend=false,piano=localStorage.piano!=='off',previewTone
const phrase=()=>anchor&&selected?phraseBetween(anchor,selected):[]
const markName=m=>m.signature?changeName(m.role):({
  tie:t('Haltebogen','Tie'),slur:t('Legatobogen','Slur'),hairpin:m.operation==='decrescendo'?'Decrescendo':'Crescendo',
  pedal:t('Haltepedal','Sustain pedal'),trillSpan:t('Trillerlinie','Trill line'),phraseSlur:t('Phrasierungsbogen','Phrasing slur'),
  alternating:t('Wechsel-Tremolo','Two-note tremolo'),tremolo:'Tremolo',arpeggio:'Arpeggio',laissezVibrer:'Laissez vibrer',glissando:'Glissando',
  breath:m.value==='caesura'?t('Zäsur','Caesura'):t('Atemzeichen','Breath mark'),
  lyric:t('Strophe ','Verse ')+m.verse+' · '+m.value,
  dynamic:t('Dynamik','Dynamics'),articulation:t('Artikulation','Articulation'),fingering:t('Fingersatz','Fingering'),
  tuplet:divisionName(m.event.tuplet),text:t('Text','Staff text'),harmony:t('Akkordsymbol','Chord symbol'),beam:t('Balken','Beam')
})[m.role]
const pitchLabel=p=>t(displayPitch(p).replace(/^B(♭?)/,(_,flat)=>flat?'B':'H'),displayPitch(p))
let doc,index,selected,head=0,advance=false,input=false,add=false,duration='4',onSelect
let loading,writing,epoch=0,chain=Promise.resolve(),isValid=false,over
const historyFocus=new Map(),trail=editTrail()
const active=()=>!strip.hidden
let pads=true
const keyboardOpen=()=>selected?.drums?pads:piano
const drumInfo=value=>drumKit.find(d=>d.value===value)
const drumKeys=event=>event.drums.map(value=>drumInfo(value).midi)
const currentPitch=()=>selected?.pitches[head]
const attack=()=>repitchPoint(selected,head,advance)
const target=()=>repitching()?attack()?.event:input&&advance?selected?.next:selected
const startControl=$('restOffset')
let restTarget,starts=[],startAt=0
const entryPoint=e=>e===restTarget?starts.find(p=>p.offset===startAt):null
function entryOffset(event,action,pitch){
  if(action!=='input')return {}
  const point=entryPoint(event)
  if(inserting()&&input)return point?.offset?{mode:'insert',offset:point.offset}:{mode:'insert'}
  if(pitch==='r')return point?.offset?{offset:point.offset}:{}
  if(!event.freeRest)return {}
  return point?.offset?{offset:point.offset,acrossBars:true}:{acrossBars:true}
}
function setStart(offset){
  if(!starts.some(p=>p.offset===offset))return
  startAt=offset
  staffAim=null
  pages.focus({preventScroll:true})
  clearHover()
  draw()
}
startControl.onchange=()=>setStart(Number(startControl.value))
function showStarts(event){
  if(event!==restTarget)startAt=0
  restTarget=event
  const exact=staffAim?.event===event?staffAim?.offset:0
  starts=repitching()?[]:restGrid(event,duration,exact,inserting())
  startControl.hidden=!starts.length
  delete caret.dataset.position
  if(!entryPoint(event))startAt=0
  const bar=entryMode==='input'&&carriedTo(event,duration,startAt)
  const hint=[input&&entryMode!=='input'&&(rhythmOnly()&&rhythmRest?t('Pause','Rest'):entryTypes()[entryMode].label),entryPoint(event)?.label,bar&&t('Gebunden bis Takt ','Tied into bar ')+bar].filter(Boolean)
  if(hint.length)caret.dataset.position=hint.join(' · ')
  if(!starts.length)return
  const prefix=t('Einsatz','Start')
  startControl.replaceChildren(...starts.map(p=>new Option(p.label?prefix+' '+p.label:
    t('Pausenanfang','Start of rest'),String(p.offset))))
  startControl.value=String(startAt)
}
export const editing=()=>active()
export const currentBar=()=>active()?selected?.bar:undefined
export function playbackRange(){
  if(!active()||!selected)return null
  if(block)return [block.start,block.end]
  if(picks.length)return [picks[0].event.box.k,picks.at(-1).event.box.k]
  const a=selected.box.k,b=(anchor||mark?.last||selected).box.k
  return [Math.min(a,b),Math.max(a,b)]
}
export function editPoint(){
  if(!active()||!selected)return null
  const aim=staffAim?.event===selected?staffAim:null
  return {...address(selected),head,beat:aim?.onset??selected.onset,voice:aim?.voice??selected.voice??1}
}
export function jump(bar){
  if(!active()||!isValid||writing)return false
  const options=index?.ordered.filter(event=>event.bar===bar)||[]
  const event=options.find(e=>e.stream===selected?.stream&&e.voice===selected.voice)||
    options.find(e=>e.stream===selected?.stream)||options[0]
  if(!event)return false
  fingers=false
  focus(event)
  pages.focus({preventScroll:true})
  return true
}

function flag(message=''){
  $('editFeedback').textContent=message
  $('editFeedback').hidden=!message
}
export function errorText(e){
  const conflict=/^([A-Za-z]+)\.(\d+) needs an unmarked full-measure rest to change its length\.$/.exec(e.message)
  if(conflict)return t('Takt '+conflict[2]+' in '+conflict[1]+' braucht für die neue Länge eine freie Ganztaktpause.',e.message)
  const translations={
    'Remove only staves with unmarked rests.':'Entfernen geht nur bei leeren Zeilen mit freien Pausen. Die Noten bleiben erhalten.',
    'Switch to concert pitch to edit this passage.':'Wechsle zu „Klingend“, um diese Passage zu bearbeiten.',
    'Choose a written part transposition.':'Wähle die Stimmung der Einzelstimme.',
    'Choose one pitched staff with explicit major or minor keys.':'Wähle eine einzelne Notenzeile mit einer Dur- oder Molltonart.',
    'Edit this passage in score.ly before transposing the part.':'Für diese Stimme ist eine Bearbeitung in score.ly erforderlich.',
    'Edit this ensemble in score.ly.':'Bearbeite diese Besetzung im Quelltext von score.ly.',
    'Choose a valid ensemble.':'Prüfe die Instrumente und ihre Reihenfolge.',
    'Choose a valid staff order and clefs.':'Prüfe die Reihenfolge und die Schlüssel.',
    'Check the name and abbreviation.':'Prüfe Instrumentenname und Kurzform.',
    'Choose a supported sound.':'Wähle einen Klang aus der Liste.',
    'Choose a drum instrument.':'Wähle ein Schlaginstrument.',
    'Edit this drum passage in score.ly.':'Bearbeite diese Schlagzeugpassage in score.ly.',
    'Remove the tie or marking first.':'Entferne zuerst den Haltebogen oder das Zeichen.',
    'Choose an unmarked rest or an equal-length single hit.':'Wähle eine freie Pause oder einen einzelnen Schlag gleicher Dauer.',
    'This instrument is already in the chord.':'Dieses Instrument erklingt hier schon.',
    'Select a drum hit.':'Wähle einen Schlag aus.',
    'Choose sharps, flats or the local key.':'Wähle Kreuz, Be oder die örtliche Tonart.',
    'Select a pitched note to respell.':'Wähle für die Umdeutung mindestens eine Note.',
    'Choose up, down or automatic placement.':'Wähle oben, unten oder automatisch.',
    'Dynamics cannot be placed above or below the staff manually.':'Ariolos bestimmt die Seite für Dynamikzeichen automatisch.',
    'Cannot determine the meter for these rests.':'Die Taktart dieser Pausen ist nicht eindeutig.',
    'Choose whether to transpose chord symbols.':'Wähle, ob die Akkordsymbole mittransponiert werden.',
    'This interval requires a double accidental in a chord symbol.':'Das Akkordsymbol bräuchte ein Doppelvorzeichen. Wähle ein anderes Intervall oder nimm die Akkordsymbole aus der Transposition.',
    'Enter a valid chord symbol.':'Gib ein gültiges Akkordsymbol ein.',
    'Choose a single chord symbol.':'Wähle ein einzelnes Akkordsymbol.',
    'Move the chord symbol within the same staff and voice.':'Verschiebe das Akkordsymbol innerhalb derselben Notenzeile und Stimme.',
    'This position already has a chord symbol.':'An dieser Stelle steht bereits ein Akkordsymbol.',
    'Edit these chord symbols in score.ly.':'Bearbeite diese Akkordsymbole in score.ly.',
    'Choose whether to replace or insert notes.':'Wähle Ersetzen oder Einschieben.',
    'Insert needs enough unmarked rests at the end of the passage.':'Zum Einschieben fehlen freie Pausen am Ende der Passage. Hänge einen Takt an oder wähle einen kürzeren Notenwert.',
    'Insert cannot cross this change or repeat.':'Beim Einschieben kann die Musik diesen Wechsel oder die Wiederholung nicht überschreiten.',
    'Select all heads of each chord to transpose grace notes.':'Wähle für Vorschläge alle Töne jedes Akkords aus.',
    'Grace notes can only be moved by a semitone or octave.':'Vorschläge kannst du um einen Halbton oder eine Oktave versetzen.',
    'Choose a block of consecutive bars.':'Wähle aufeinanderfolgende Takte.',
    'Choose between 1 and 128 bars.':'Wähle zwischen 1 und 128 Takten.',
    'Choose a range of whole measures on one or more staves.':'Wähle ganze Takte in einer oder mehreren Notenzeilen.',
    'Choose each source and destination voice only once.':'Ordne jeder gewählten Stimme ein eigenes Ziel zu. Jede Stimme darf auf jeder Seite nur einmal vorkommen.',
    'Choose existing source voices and consecutive destination voices.':'Wähle vorhandene Quellstimmen und ergänze neue Zielstimmen ohne Lücken.',
    'Choose a visible note or rest.':'Wähle eine Stimme mit mindestens einer sichtbaren Note oder Pause.',
    'Choose two to four adjacent staves in score order.':'Wähle zwei bis vier benachbarte Notenzeilen von oben nach unten.',
    'Choose pitched staves for chords.':'Wähle Notenzeilen ohne Schlagzeug.',
    'Select at least one chord.':'Wähle oben mindestens einen Akkord aus.',
    'Choose enough staves for every chord tone.':'Wähle für jeden Akkordton eine eigene Notenzeile.',
    'Choose single-note lines with the same rhythm.':'Wähle einstimmige Zeilen mit demselben Rhythmus.',
    'Each chord tone must have a distinct sounding pitch.':'Zwei Akkordtöne klingen gleich hoch. Wähle unterschiedliche Tonhöhen.',
    'A tied note would change staves.':'Ein gehaltener Ton würde die Notenzeile wechseln. Passe den Akkord oder den Haltebogen an.',
    'Use simple notes, rests and matching articulations.':'Wähle Noten und Pausen mit übereinstimmenden Artikulationen.',
    'Voice mapping requires pitched staves.':'Die Stimmenzuordnung ist für Schlagzeug noch nicht verfügbar.',
    'Choose one destination staff for each source staff.':'Wähle für jede Notenzeile eine Zielzeile.',
    'Edit this staff range in score.ly.':'Bearbeite diesen Taktbereich in score.ly.',
    'Keep comments and changes outside the selected measures.':'Wähle einen Bereich ohne eingebettete Kommentare oder Wechsel.',
    'A line or tie crosses the selection boundary.':'Eine Linie oder ein Bogen reicht über die Auswahl hinaus.',
    'The source and destination measures must have the same length.':'Quell- und Zieltakte brauchen dieselbe Länge.',
    'Keep percussion on a percussion staff.':'Wähle für Schlagzeug eine Schlagzeugzeile.',
    'Choose a note or rest after the start of the bar.':'Wähle eine Note oder Pause nach dem Taktanfang.',
    'Choose at least two consecutive full bars.':'Wähle mindestens zwei aufeinanderfolgende vollständige Takte.',
    'Edit these bar boundaries in score.ly.':'Bearbeite diese Taktgrenzen in score.ly.',
    'The selection already starts with a different dynamic.':'Am Beginn der Auswahl steht bereits eine andere Dynamik.',
    'Choose a different destination staff.':'Wähle eine andere Notenzeile als Ziel.',
    'Select dynamics or complete hairpins.':'Wähle eine Dynamik oder eine vollständige Gabel aus.',
    'Select the entire hairpin.':'Erweitere die Auswahl bis zu beiden Enden der Gabel.',
    'The destination has no event at this beat.':'An einer benötigten Zählzeit fehlt in der Zielstimme eine Note oder Pause.',
    'The destination has a different dynamic.':'An dieser Stelle steht in der Zielstimme eine andere Dynamik.',
    'The destination has a different hairpin.':'In der Zielstimme steht an dieser Stelle eine andere Gabel.',
    'All dynamics are already present on the destination staff.':'Auf der Zielzeile stehen bereits alle gewählten Dynamikzeichen und Gabeln.',
    'Adding this dynamic would change a hairpin.':'Diese Dynamik würde eine offene Gabel verändern.',
    'Select a dynamic shared by two hairpins.':'Wähle die Dynamik am Übergang zwischen zwei Gabeln.',
    'Move the transition between the two outer endpoints.':'Bleibe beim Verschieben zwischen den beiden äußeren Endpunkten.',
    'Choose a single, double or final barline.':'Wähle einen einfachen, doppelten oder abschließenden Taktstrich.',
    'Edit this barline in score.ly.':'Bearbeite diesen Taktstrich in score.ly.',
    'Choose a repeat range and a count from 2 to 999.':'Wähle den Taktbereich und 2 bis 999 Durchgänge.',
    'Choose consecutive endings after the common measures.':'Setze die Klammern nacheinander hinter die gemeinsamen Takte.',
    'There is no repeat in this measure.':'Dieser Takt gehört zu keiner Wiederholung.',
    'This passage overlaps another repeat.':'Dieser Bereich überschneidet sich mit einer anderen Wiederholung.',
    'A line or tie crosses a repeat boundary.':'Eine Linie oder ein Bogen reicht über die Wiederholungsgrenze hinaus.',
    'This repeat would make playback too long.':'Diese Wiederholung würde die Wiedergabe zu lang machen.',
    'Edit these repeats in score.ly.':'Bearbeite diese Wiederholungen in score.ly.',
    'Choose a short rehearsal label of up to 40 characters.':'Gib eine Bezeichnung mit bis zu 40 Zeichen ein.',
    'Edit this rehearsal mark in score.ly.':'Bearbeite dieses Probenzeichen in score.ly.',
    'Choose a different destination bar for this rehearsal mark.':'Wähle einen anderen Takt für dieses Probenzeichen.',
    'The destination already has a rehearsal mark.':'Am Ziel steht bereits ein Probenzeichen.',
    'Choose two different rehearsal marks to exchange.':'Wähle zwei unterschiedliche Probenzeichen zum Tauschen.',
    'Choose two existing rehearsal marks to exchange.':'Zum Tauschen müssen beide Takte ein Probenzeichen haben.',
    'This measure has no rehearsal mark.':'In diesem Takt steht kein Probenzeichen.',
    'Choose a supported time signature.':'Wähle eine gültige Taktart.',
    'Choose at least two positive beat groups adding up to the numerator.':'Die Gruppen müssen zusammen den Zähler ergeben.',
    'Edit this meter change in score.ly.':'Bearbeite diesen Taktartwechsel in score.ly.',
    'Edit this passage in score.ly before rebarring.':'Diese Passage lässt sich noch nicht sicher umtakten. Bearbeite sie in score.ly.',
    'Set the time signature at the next ending first.':'Setze zuerst die Taktart am Anfang der folgenden Klammer. So bleibt der Taktwechsel beim Sprung eindeutig.',
    'Use a numerator up to 255 and a denominator up to 64 for repeated music.':'Bei Wiederholungen unterstützt die MIDI-Wiedergabe Taktarten bis Zähler 255 und Nenner 64.',
    'The initial time signature cannot be removed.':'Die anfängliche Taktart muss erhalten bleiben.',
    'This measure has no meter change.':'In diesem Takt steht kein Taktartwechsel.',
    'The pickup is longer than the new measure.':'Der Auftakt ist länger als der neue Takt.',
    'Keep at least one full measure.':'Ein vollständiger Takt muss bleiben.',
    'Choose a pickup duration or clear it.':'Wähle die Länge des Auftakts oder entferne ihn.',
    'Edit this pickup in score.ly.':'Bearbeite diesen Auftakt in score.ly.',
    'There is no pickup to remove.':'Die Partitur hat keinen Auftakt.',
    'Choose a pickup shorter than the opening measure.':'Der Auftakt muss kürzer sein als der erste volle Takt.',
    'This change would cut into the pickup music.':'Diese Länge würde Noten im Auftakt abschneiden.',
    'Only remove a silent pickup with no attached changes or marks.':'Entferne vor dem Auftakt die Noten, Wechsel und Zeichen darin.',
    'Edit this bar in score.ly. Check for changes of meter, voices or spans across the bar line.':'Bitte bearbeite diesen Takt in score.ly. Prüfe Taktwechsel, Stimmen und taktübergreifende Zeichen.',
    'Select at least two pitched events.':'Wähle mindestens zwei klingende Positionen.',
    'Choose a single verse.':'Wähle genau eine Strophe.',
    'Edit these lyrics in score.ly.':'Bearbeite diesen Liedtext in score.ly.',
    'Choose a position inside the selected note or rest.':'Wähle einen Einsatz innerhalb der Note oder Pause.',
    'Confirm splitting this note or rest to add a chord symbol.':'Bestätige die Teilung für das spätere Akkordsymbol.',
    'Choose a position that leaves two writable durations.':'Wähle einen Einsatz, der zwei schreibbare Notenwerte ergibt.',
    'Split only plain notes, chords or rests in a single voice without lyrics or repeats.':'Teile nur einfache Noten, Akkorde oder Pausen in einer Stimme ohne Liedtext, Wiederholungen und offene Linien.',
    'Select a sung note for the syllable.':'Wähle eine singbare Note für die Silbe.',
    'Use one syllable per sung note, with _ to skip a note.':'Setze pro Note eine Silbe oder überspringe eine Note mit _.',
    'Enter a valid verse with up to 16384 characters.':'Gib eine gültige Strophe mit bis zu 16 384 Zeichen ein.',
    'Enter a single syllable of up to 80 characters.':'Gib eine einzelne Silbe mit bis zu 80 Zeichen ein.',
    'Choose either a hyphen or an extender.':'Wähle entweder einen Trennstrich oder eine Verlängerung.',
    'Choose an existing verse or the next verse.':'Wähle eine vorhandene oder die nächste Strophe.',
    'A staff can hold up to eight editable verses.':'Pro Notenzeile kannst du bis zu acht Strophen bearbeiten.',
    'This change would shift the lyrics.':'Die Änderung würde Silben anderen Noten zuordnen. Bearbeite Noten und Liedtext gemeinsam in score.ly.',
    'A grace note or its principal would overlap the same pitch in another voice.':'Vorschlag oder Hauptnote würde denselben Ton einer anderen Stimme unterbrechen.',
    'Edit this grace group in score.ly.':'Bearbeite diese Vorschlagsgruppe in score.ly.',
    'Choose fewer grace notes for this short tuplet note.':'Diese Note in der Teilung ist zu kurz. Wähle weniger Vorschläge.',
    'Choose a grace group.':'Wähle eine Vorschlagsgruppe.',
    'Choose a grace style and one to sixteen notes.':'Wähle die Vorschlagsart und eine bis sechzehn Noten.',
    'Choose a pitch and duration for each grace note.':'Wähle Tonhöhe und Dauer für jeden Vorschlag.',
    'This note has no grace group.':'Diese Note hat keine Vorschläge.',
    'Remove the grace group first.':'Entferne zuerst die Vorschläge an der Hauptnote.',
    'Remove the incoming tie or glissando first.':'Entferne zuerst den ankommenden Haltebogen oder das Glissando.',
    'Choose a position inside a rest.':'Wähle eine Position innerhalb der Pause.',
    'Add a bar to finish this note.':'Diese Note reicht über das Stückende hinaus. Ergänze einen weiteren Takt mit + Takt.',
    'Continue across the barline only through unmarked rests in the same voice.':'Zum Überbinden brauchst du freie Pausen in derselben Stimme des Folgetakts.',
    'Choose an unmarked rest outside a tuplet.':'Wähle eine freie Pause außerhalb einer rhythmischen Teilung.',
    'This note needs more free rests in the same bar.':'Für diese Note fehlen freie Pausen im selben Takt.',
    'Select at least two events for the pedal.':'Wähle mindestens zwei Positionen für das Pedal.',
    'Another voice controls the pedal here.':'Hier steuert eine andere Stimme das Pedal.',
    'Remove the single trill sign before starting a trill line here.':'Entferne zuerst das einzelne Trillerzeichen.',
    'Check the preceding voices in score.ly.':'Prüfe die vorangehenden Stimmen in score.ly.',
    'Choose two consecutive single notes for a glissando.':'Ein Glissando braucht zwei aufeinanderfolgende Einzeltöne.',
    'Choose a note, chord or ordinary rest for a breath mark.':'Setze das Atemzeichen an eine Note, einen Akkord oder eine gewöhnliche Pause.',
    'Select two adjacent notes or chords of equal length in one bar.':'Wähle zwei aufeinanderfolgende, gleich lange Noten oder Akkorde in einem Takt.',
    'Choose a subdivision that divides each note exactly.':'Wähle eine Unterteilung, die genau in beide Noten passt.',
    'Remove the alternating tremolo first.':'Löse zuerst das Wechsel-Tremolo am gedruckten Balken auf.',
    'Remove ties, beams and other tremolos first.':'Entferne zuerst Haltebögen, manuelle Balken und andere Tremoli.',
    'Edit this alternating tremolo in score.ly.':'Bearbeite dieses Wechsel-Tremolo in score.ly.',
    'Choose 1 to 12 different pitches for the chord.':'Wähle bis zu zwölf verschiedene Töne.',
    'Choose an unmarked rest or insert the chord before existing notes.':'Wähle eine freie Pause oder schiebe den Akkord mit ⇧ N vor die Noten.',
    'Choose a visible or hidden rest.':'Wähle eine sichtbare oder ausgeblendete Pause.',
    'Only an unmarked rest outside a tuplet can change visibility.':'Wähle eine freie Pause ohne Zeichen außerhalb einer rhythmischen Teilung.',
    'Keep at least one visible note or rest in this staff.':'Mindestens eine Note oder Pause muss in dieser Notenzeile sichtbar bleiben.',
    'Choose a shorter tremolo subdivision.':'Wähle eine kürzere Unterteilung für das Tremolo.',
    'Choose a chord with at least two notes.':'Wähle einen Akkord mit mindestens zwei Tönen.',
    'Remove the playing sign before replacing this note.':'Entferne zuerst das Spielzeichen an dieser Note.',
    'Remove the arpeggio before deleting this chord tone.':'Entferne zuerst das Arpeggio am Akkord.',
    'Remove the outgoing tie first.':'Löse zuerst den ausgehenden Haltebogen.',
    'Remove the laissez vibrer sign first.':'Entferne zuerst das Zeichen für Laissez vibrer.',
    'This span would overlap another marking.':'Hier liegt bereits ein anderes Zeichen. Prüfe die Endpunkte.',
    'Choose a rest on the same beat.':'Wähle eine Pause auf derselben Zählzeit wie der Phrasenanfang.',
    'Choose a valid paste destination.':'Wähle eine gültige Stelle zum Einsetzen.',
    'An exchange cannot replace music.':'Beim Tauschen bleibt die Musik an beiden Stellen erhalten.',
    'Source and destination overlap.':'Auswahl und Ziel überlappen sich. Wähle eine andere Stelle.',
    'The destination contains music or markings.':'Am Ziel stehen bereits Noten oder Zeichen.',
    'Add bars to fit the entire passage.':'Hänge weitere Takte an, damit die ganze Passage Platz hat.',
    'A barline would split a protected note or group.':'Ein Taktstrich würde eine geschützte Note oder Gruppe trennen.',
    'Select complete events at the destination.':'Wähle ein Ziel, an dem die Passage keine Note oder Gruppe anschneidet.',
    'Keep comments and changes outside the destination.':'Wähle ein Ziel ohne Kommentare oder Wechsel.',
    'Move or paste passages with lyrics in score.ly.':'Übertrage Passagen mit Liedtext in score.ly.',
    'Choose half or double duration.':'Wähle halbe oder doppelte Dauer.',
    'This rhythm cannot be scaled safely.':'Dieser Rhythmus lässt sich hier nicht sicher halbieren oder verdoppeln.',
    'Choose an interval of up to two octaves.':'Wähle ein Intervall bis zu zwei Oktaven.',
    'This interval requires more than a double accidental.':'Dieses Intervall erfordert mehr als ein doppeltes Vorzeichen.',
    'The transposed pitch is out of range.':'Der transponierte Ton liegt außerhalb des Tonumfangs.',
    'Cannot determine the local key for this passage.':'Die Tonart dieser Passage ist unklar.',
    'Choose a passage starting in a major or minor key.':'Wähle einen Abschnitt, der in Dur oder Moll beginnt.',
    'Choose a target key and direction instead of an interval.':'Wähle eine Zieltonart und eine Richtung oder ein Intervall.',
    'Choose whole measures on all staves to transpose with key signatures.':'Wähle ganze Takte auf allen Notenzeilen, um die Tonart mitzuändern.',
    'Choose a passage with pitched notes.':'Wähle Takte mit Noten oder eine andere Tonart.',
    'Choose a different target key or direction.':'Wähle eine andere Zieltonart oder Richtung.',
    'Choose a different voice on the same staff.':'Wähle eine andere Stimme im selben System.',
    'The destination voice needs unmarked rests at the same time.':'Die Zielstimme braucht freie Pausen an derselben Stelle.',
    'Edit these voices in score.ly.':'Bearbeite diese Stimmen in score.ly.',
    'Changing voices would alter playback.':'Der Stimmwechsel würde die Wiedergabe verändern. Prüfe gleichzeitig gesetzte Zeichen.',
    'Dynamics would affect another voice on this staff.':'Die Dynamik würde auch eine andere Stimme in dieser Notenzeile ändern.',
    'Copy needs enough consecutive unmarked rests.':'Zum Einsetzen fehlen aufeinanderfolgende freie Pausen.',
    'Select a continuous passage of simple notes and rests.':'Wähle eine durchgehende Folge einfacher Noten und Pausen.',
    'The bar lengths do not match.':'Die Taktlängen stimmen nicht überein.',
    'Select the entire phrase including its end.':'Wähle die gesamte Phrase einschließlich ihres Endes.',
    'Select the entire tie.':'Nimm beide Enden des Haltebogens in die Auswahl auf.',
    'Choose a destination outside existing spans.':'Wähle ein Ziel außerhalb bestehender Bögen und Gabeln.',
    'Choose a pitched note after the start of the span.':'Wähle eine Note nach dem Anfang des Zeichens.',
    'Choose a pitched note before the end of the span.':'Wähle eine Note vor dem Ende des Zeichens.',
    'Move only one endpoint at a time.':'Verschiebe nur ein Ende auf einmal.',
    'There is more than one such marking. Edit them in score.ly.':'Hier stehen mehrere Zeichen. Klicke direkt auf das gewünschte Zeichen.',
    'Edit these combined markings in score.ly.':'Bearbeite diese Zeichenkombination in score.ly.',
    'Move the marking to a pitched note on the same staff.':'Wähle eine Note im selben System.',
    'The destination already has this kind of marking.':'Die Zielnote trägt bereits ein solches Zeichen.',
    'Moving this dynamic would change a hairpin.':'Dadurch würde sich auch eine Dynamikgabel ändern. Prüfe ihre Endpunkte.',
    'Select the existing span with its exact endpoints.':'Wähle den genauen Anfang und das Ende des Zeichens.',
    'Choose a single existing marking.':'Wähle ein einzelnes Zeichen.',
    'Choose a fingering from 0 to 5.':'Wähle eine Ziffer von 0 bis 5.',
    'Select at least one pitched note.':'Wähle mindestens eine Note aus.',
    'Enter one line of plain text, up to 160 characters.':'Gib eine Zeile Text mit bis zu 160 Zeichen ein.',
    'Choose a single printed text instruction.':'Wähle genau eine Spielanweisung.',
    'Edit this combined text in score.ly.':'Bearbeite diese Textkombination in score.ly.',
    'Keep the beam within one bar and voice.':'Wähle Noten in derselben Stimme und im selben Takt.',
    'Select at least two adjacent notes or chords of an eighth or shorter.':'Wähle mindestens zwei benachbarte Achtel oder kürzere Noten.',
    'Select a note or chord of an eighth or shorter.':'Wähle eine Achtel oder einen kürzeren Notenwert.',
    'Select the entire manual beam.':'Wähle die gesamte Balkengruppe.',
    'Restore automatic beaming before regrouping these notes.':'Stelle zuerst die automatische Balkengruppierung wieder her.',
    'Check the manual beam instructions in score.ly.':'Prüfe die manuellen Balken in score.ly.',
    'Select a chord tone.':'Wähle einen einzelnen Ton im Akkord.',
    'Remove the whole-chord tie first.':'Löse zuerst den Haltebogen des ganzen Akkords.',
    'Remove the individual ties first.':'Löse zuerst die Haltebögen der einzelnen Akkordtöne.',
    'Tie to a single matching pitch in the next note or chord.':'Der gewählte Ton muss an der nächsten Position genau einmal vorkommen.',
    'Each tie needs one matching pitch in the next note or chord.':'Jeder Haltebogen braucht genau einen passenden Folgeton.',
    'No common pitches in consecutive notes or chords.':'Aufeinanderfolgende Noten oder Akkorde haben keinen gemeinsamen Ton.',
    'Choose a note or chord to change its total duration.':'Wähle für die Gesamtdauer eine Note oder einen Akkord.',
    'Choose a whole tied note or chord without individual ties or tuplets.':'Für die Gesamtdauer müssen alle Töne durchgehend gebunden sein und außerhalb von Triolen oder anderen Teilungen liegen.',
    'This change would remove or shift a marking.':'Dabei würde ein Zeichen entfallen oder an eine andere Stelle rücken.',
    'A longer note needs unmarked rests in the same voice.':'Zum Verlängern brauchst du freie Pausen in derselben Stimme.',
    'This duration cannot be written at that beat.':'An diesem Einsatz lässt sich diese Dauer nicht schreiben.',
    'Choose this position or the whole tie.':'Wähle diese Stelle oder die ganze Bindung.',
    'Select a whole tie with the same pitches at both ends.':'Wähle eine Bindung mit durchgehend gleichen Tönen.',
    'Nested tuplets require the source editor.':'Bearbeite verschachtelte Teilungen in score.ly.',
    'Remove the outgoing tie or command before creating a tuplet.':'Entferne zuerst den Haltebogen oder die Anweisung nach der Note.',
    'Choose a valid tuplet ratio.':'Wähle ein gültiges Teilungsverhältnis.',
    'Choose a longer or compatible note value for this tuplet.':'Wähle eine passende Gesamtdauer. Für eine Duole brauchst du zum Beispiel eine punktierte Viertel.',
    'Select a note or rest inside a tuplet.':'Wähle eine Note oder Pause innerhalb der Teilung.',
    'Only unmarked rests may follow the first note in a tuplet you dissolve.':'Zum Auflösen müssen nach der ersten Position freie Pausen stehen. So bleiben die übrigen Noten erhalten.',
    'Select the entire tuplet.':'Wähle die gesamte rhythmische Gruppe.',
    'Keep the selection in one bar and voice.':'Wähle einen Bereich innerhalb eines Takts und einer Stimme.',
    'This ratio does not fit the selected note values.':'Das Verhältnis passt nicht zu den gewählten Notenwerten.',
    'Changing this rhythm would affect another voice.':'Diese Teilung würde die Wiedergabe einer anderen Stimme verändern.',
    'A longer group needs unmarked rests immediately afterwards.':'Zum Verlängern braucht die Gruppe direkt anschließend freie Pausen.',
    'Select at least two notes or rests.':'Wähle mindestens zwei Noten oder Pausen.',
    'Select matching markings in the current score.':'Wähle passende Zeichen in der aktuellen Fassung.',
    'Select each marking only once.':'Wähle jedes Zeichen nur einmal.',
    'This marking already exists here.':'Dieses Zeichen steht hier bereits.',
    'Removing this dynamic would change a hairpin.':'Diese Dynamik schließt eine Gabel ab. Prüfe zuerst die Gabel.',
    'Select at least two notes or rests.':'Wähle mindestens zwei Noten oder Pausen.',
    'Another voice has a hairpin at this position.':'Eine andere Stimme hat hier eine Dynamikgabel.',
    'Another voice has a dynamic at this position.':'Eine andere Stimme hat hier ebenfalls eine Dynamik.',
    'Select matching noteheads in the current score.':'Wähle passende Notenköpfe in der aktuellen Fassung.',
    'Select each notehead only once.':'Wähle jeden Notenkopf nur einmal.',
    'Choose a complete rhythmic group.':'Wähle die vollständige rhythmische Gruppe.',
    'This tuplet does not fit a single note value.':'Die Teilung passt nicht in einen einzelnen Notenwert.',
    'Edit this tuplet in score.ly.':'Bearbeite diese Teilung in score.ly.',
    'Choose a supported clef.':'Wähle einen unterstützten Notenschlüssel.',
    'The initial clef cannot be removed.':'Der erste Schlüssel muss erhalten bleiben.',
    'Place the clef before the first note of the tuplet.':'Setze den Schlüssel vor die erste Note der Teilung.',
    'Edit this clef in score.ly.':'Bearbeite diesen Schlüssel in score.ly.',
    'Edit this key change in score.ly.':'Bearbeite diesen Tonartwechsel in score.ly.',
    'Choose a major or minor key with up to seven accidentals.':'Wähle Dur oder Moll mit höchstens sieben Vorzeichen.',
    'The initial key cannot be removed.':'Die anfängliche Tonart muss erhalten bleiben.',
    'This measure has no key change.':'In diesem Takt steht kein Tonartwechsel.',
    'Choose a valid tempo, note value and label.':'Prüfe Tempo, Notenwert und Bezeichnung.',
    'Edit this tempo in score.ly.':'Bearbeite diese Tempoangabe in score.ly.',
    'This part has no matching onset for a tempo change.':'In dieser Stimme fehlt ein Einsatz für den Tempowechsel.',
    'Use a fixed, playable tempo at this beat.':'Wähle für diesen Einsatz ein festes, spielbares Tempo. Verwende für „rit.“ oder „accel.“ eine Spielanweisung.',
    'This measure has no tempo marking.':'In diesem Takt steht keine Tempoangabe.',
    'A staff can contain at most four voices.':'Ein Notensystem unterstützt bis zu vier Stimmen.',
    'Select a continuous passage in a single bar and voice.':'Markiere eine zusammenhängende Stelle in einem Takt und einer Stimme.',
    'Choose a passage with writable start and end times.':'Wähle Anfang und Ende so, dass sich die Pausen mit regulären Notenwerten schreiben lassen.',
    'Adding this voice would change playback.':'Die neue Stimme würde die Wiedergabe der vorhandenen Musik ändern.',
    'Only the last voice can be removed.':'Du kannst nur die letzte Stimme entfernen.',
    'Only an empty voice without markings can be removed.':'Zum Entfernen darf die Stimme nur freie Pausen enthalten.',
    'Choose a target in the same voice.':'Wähle eine Stelle in derselben Stimme.',
    'A longer value needs unmarked rests immediately after this note in the same bar.':'Der Notenwert passt hier nicht. Verlängern geht nur über freie Pausen im selben Takt.',
    'This pitch is already in the chord.':'Dieser Ton ist bereits im Akkord.',
    'A tie needs a following note or rest.':'Für einen Haltebogen fehlt die nächste Note oder Pause.',
    'Tie only matching pitches or continue into a rest.':'Ein Haltebogen braucht denselben Folgeton oder eine Pause.',
    'Append needs a simple bar sequence and one stream per staff. Edit this score in the source view.':'Für diese Taktfolge oder Stimmenaufteilung bitte den Takt in score.ly ergänzen.'
  }
  return t(translations[e.message]||e.message,e.message)
}

// The toolbar symbols are icons only. Printed symbols come from the engraver.
function noteIcon(value){
  const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg')
  svg.setAttribute('viewBox','0 0 24 26')
  svg.setAttribute('aria-hidden','true')
  const path=(d,fill='none')=>{
    const p=document.createElementNS(ns,'path')
    p.setAttribute('d',d);p.setAttribute('fill',fill);svg.append(p)
  }
  if(value===1)path('M5 13a7 4.5 0 1 0 14 0a7 4.5 0 1 0-14 0M9 10l5 6')
  else{
    path('M13 18C12 15 3 18 4 22S15 22 13 18Z',value>2?'currentColor':'none')
    path('M13 19V3')
    for(let i=0;i<Math.log2(value/4);i++)path('M13 '+(3+3*i)+'q7 4 5 8')
  }
  return svg
}
for(const v of values){
  const b=el('button')
  b.dataset.value=v
  b.append(noteIcon(+v))
  $('noteValues').append(b)
}
for(const digit of digits){
  const b=el('button','',digit)
  b.dataset.finger=digit
  $('fingerDigits').append(b)
}

export function labels(){
  const scope=$('markScope'),previous=scope.value
  scope.replaceChildren(new Option(t('Gesamte Ansicht','Entire view'),'score'),
    new Option(t('Diese Notenzeile','This staff'),'staff'),
    new Option(t('Diese Stimme','This voice'),'voice'),
    new Option(t('Dieses System','This system'),'system'),
    new Option(t('Takt dieser Zeile','Bar on this staff'),'bar'))
  scope.value=previous||'score'
  for(const [i,b] of [...$('noteValues').children].entries()){
    const name=t(['Ganze','Halbe','Viertel','Achtel','Sechzehntel','Zweiunddreißigstel','Vierundsechzigstel','Hundertachtundzwanzigstel'],
      ['Whole','Half','Quarter','Eighth','16th','32nd','64th','128th'])[i]
    b.title=name+(i<7?' · '+(7-i):'')
    b.setAttribute('aria-label',b.title)
  }
  $('dynamic').replaceChildren(new Option(t('Dynamik','Dynamics'),''),
    ...'ppppp pppp ppp pp p mp mf f ff fff ffff fffff fp sf sfz sff sfp sp spp fz rfz n'.split(' ').map(s=>new Option(s,s)))
  $('barDynamic').replaceChildren(...Array.from($('dynamic').options,o=>new Option(o.text,o.value)))
  for(const [id,empty] of [['hairpinFrom',t('Von','From')],['hairpinTo',t('Bis','To')]]){
    $(id).replaceChildren(new Option(empty+' —',''),...Array.from($('dynamic').options).slice(1).map(o=>new Option(o.text,o.value)))
  }
  tool('text').title=t('Text über oder unter der Note','Staff text above or below the note')+' · '+(api.mac?'⌘':'Ctrl+')+'T'
  draw()
}

function locate(node,event,h=0,y,x){
  node.remove()
  clearMarkTrace(node)
  if(!event)return
  const a=event.heads[h]||event.heads[0]
  node.dataset.anchor=a.a
  const isCaret=node===caret, ghost=y!=null
  Object.assign(node.style,{
    left:pct(x??(isCaret?a.left-.005:a.left+a.width/2)),
    top:pct(y??(isCaret&&event.staff?event.staff.y+2*event.staff.space:a.top+a.height/2)),
    width:isCaret?'2px':ghost?pct(event.staff.space*1.72):'calc('+pct(a.width)+' + 5px)',
    height:isCaret?pct((event.staff?.space||a.height)*5.5):ghost?pct(event.staff.space):'calc('+pct(a.height)+' + 5px)'
  })
  pages.children[event.page]?.append(node)
}

function drawPicks(){
  const signs=!!mark,rests=!signs&&printedRest(selected)
  $('noteTools').hidden=$('markTools').hidden=true
  $('pickTools').hidden=false
  const list=$('pickList')
  list.hidden=false
  tool('pickDown').hidden=tool('pickUp').hidden=tool('pickMarks').hidden=signs||rests
  tool('pickHide').hidden=!rests
  tool('pickErase').hidden=!signs
  const labels={dynamic:t('Dynamikzeichen','dynamics'),fingering:t('Fingersätze','fingerings'),
    articulation:t('Artikulationen','articulations')}
  $('pickCount').textContent=picks.length+' '+(labels[mark?.role]||(rests?t('Pausen','rests'):t('Töne','notes')))
  for(const item of picks){
    const node=el('div','pickedItem '+(signs?'markBox':'noteRing'))
    if(signs){
      node.dataset.anchor=item.anchor.a
      markBox(node,item)
    }else locate(node,item.event,item.head)
    pickHighlights.push(node)
    const name=signs?item.role==='articulation'?articulationName(item.value):item.value:
      rests?restName(item.event):pitchLabel(item.event.pitches[item.head])
    const b=el('button','',name)
    const place=positionLabel(item,doc.summary)
    b.title=t('Aus Auswahl nehmen','Remove from selection')+' · '+name+' · '+place
    b.setAttribute('aria-label',b.title)
    b.append(el('small','',t('T. ','Bar ')+item.event.bar),icon('close'))
    b.disabled=!isValid||!!writing
    b.onpointerenter=b.onfocus=()=>node.classList.add('identify')
    b.onpointerleave=b.onblur=()=>node.classList.remove('identify')
    b.onclick=e=>{
      e.stopPropagation()
      if(writing||!isValid||!picks.includes(item))return
      pages.focus({preventScroll:true})
      pickTogether(signs?{event:item.event,mark:item}:item)
    }
    list.append(b)
  }
}

function draw(scroll=false){
  while(pickHighlights.length)pickHighlights.pop().remove()
  $('pickList').replaceChildren()
  $('pickList').hidden=true
  $('pickTools').hidden=true
  const drums=!!selected?.drums
  strip.classList.toggle('drumEditing',drums)
  if(!input||drums){entryMode='input';rhythmRest=false;rhythmDots=''}
  $('editToggle').disabled=!isValid&&!active()
  $('sourceToggle').disabled=!isValid||writing
  press($('editToggle'),active())
  pages.classList.toggle('editing',active())
  pages.classList.toggle('inputMode',active()&&input)
  const range=phrase(),multi=range.length>1,object=!!mark||multi||fingers||!!block
  showStarts(active()&&input&&!object&&!add?target():null)
  showSelection(active()&&multi?range:[],active()&&!picks.length?mark:null)
  if(!active()||!mark||picks.length||!isValid)$('markOptions').hidePopover()
  midi.status()
  const grace=mark?.role==='grace'
  const mode=entryTypes()[entryMode]
  const visible=active()&&keyboardOpen()
  updatePiano({visible,event:grace?{...selected,pitches:[mark.value]}:selected,head:grace?0:head,input,entryMode,label:mode.label,add,enabled:isValid&&(!!selected||writing)})
  updateDrums({event:visible&&drums?selected:null,head,input,add,enabled:isValid&&!object})
  if(!active()){ring.remove();caret.remove();clearHover();drawBars(null,null);return}
  const pitch=unpack(currentPitch()), d=repitching()?target()?.duration||'':input?duration:selected?.duration||''
  const available=isValid&&!!selected
  for(const b of strip.querySelectorAll('button,select')){
    b.disabled=!available&&!['select','input','append','help','piano','settings'].includes(b.dataset.tool)
  }
  tool('ensemble').disabled=tool('settings').disabled=tool('append').disabled=!isValid
  tool('bars').disabled=!available
  tool('changes').disabled=!available||object
  tool('graces').disabled=!available||!pitch||!!selected?.alternating||(selected?.graceLimit===0&&!selected.grace)
  press(tool('graces'),!!selected?.grace)
  tool('lyrics').hidden=!selected?.lyrics
  press(tool('lyrics'),!!selected?.lyrics?.verses.some(v=>v.items[selected.lyricIndex]?.value))
  rhythmControls({tool,selected,point:target(),available,object,range})
  if(multi&&range[0].bar===range.at(-1).bar){
    tool('tuplet').disabled=tool('division').disabled=!available
    tool('tuplet').title=t('Auswahl rhythmisch gruppieren','Group selected rhythms')
    tool('tuplet').setAttribute('aria-label',tool('tuplet').title)
  }
  $('noteTools').hidden=object
  drawBars(grid,block,clipboard,tool,scroll,!!doc.partId)
  if(block){
    tool('barMarkings').disabled=!available||!block.events.some(e=>e.pitches.length)
    $('voice').disabled=true
  }
  $('fingerTools').hidden=!fingers
  if(fingers)drawFingers()
  tool('fingers').disabled=!available||!pitch
  tool('fingers').hidden=!pitch&&!input
  const restButton=tool('restVisibility'),count=grid?.hiddenRests.length||0
  restButton.hidden=!count&&!printedRest(selected)
  restButton.classList.toggle('hasHidden',!!count)
  restButton.title=count?t('Ausgeblendete Pausen','Hidden rests')+' · '+count+' · ⇧ V':
    t('Pause ausblenden · V','Hide rest · V')
  restButton.setAttribute('aria-label',restButton.title)
  $('phraseTools').hidden=!multi
  $('markTools').hidden=!mark
  press(tool('piano'),keyboardOpen())
  press(tool('phrase'),extend)
  tool('paste').hidden=!clipboard
  tool('paste').disabled=!available
  tool('paste').classList.toggle('pendingMove',!!clipboard?.cut)
  const pasteLabel=clipboard?.cut?t('Verschieben','Move'):t('Einsetzen','Paste')
  tool('paste').querySelector('.caption').textContent=pasteLabel
  if(clipboard){
    const hint=pasteLabel+' · '+t('Aus Takt ','From bar ')+clipboard.bar+
      (clipboard.streams?t(' · ⇧ für Stimmen',' · Shift to choose voices'):t(' · Mit ⇧ für Optionen',' · Hold Shift for options'))+
      t(' · Tauschen ',' · Exchange ')+(api.mac?'⌘ ⇧ X':'Ctrl Shift X')
    tool('paste').title=hint
    tool('paste').setAttribute('aria-label',hint)
  }
  if(multi){
    const a=range[0].bar,b=range.at(-1).bar
    $('phraseName').textContent=(a===b?t('Takt ','Bar ')+a:t('Takte ','Bars ')+a+'–'+b)+' · '+range.length+t(' Positionen',' positions')
  }
  if(mark)drawMark()
  tool('prev').disabled=!available||!selected.prev
  tool('next').disabled=!available||!selected.next
  for(const id of ['tie','delete','chord','up','down','sharp','flat','natural','alterations'])tool(id).disabled=!available||!pitch
  tool('tieOptions').hidden=!pitch
  tool('tieOptions').disabled=!available||!pitch
  const scope=tool('tieScope')
  scope.hidden=wholeChain(selected).length<2
  press(scope,chainScope)
  scope.querySelector('.caption').textContent=chainScope?t('Ganze Bindung','Whole tie'):t('Nur hier','Here only')
  scope.title=chainScope?t('Töne entlang der ganzen Bindung ergänzen oder löschen. Klicken für nur diese Stelle.',
    'Add or remove pitches throughout the tie. Click to edit just this position.'):
    t('Töne nur hier ergänzen oder löschen. Klicken für die ganze Bindung.',
      'Add or remove pitches here only. Click to edit the whole tie.')
  tool('headTie').hidden=!selected?.chord
  tool('headTie').disabled=!available||!selected?.chord
  press(tool('headTie'),selected?.tied||selected?.headMarks[head]?.tied)
  press(tool('select'),!input&&!fingers)
  press(tool('input'),input)
  const entry=tool('input')
  entry.classList.toggle('inserting',inserting())
  entry.querySelector('.caption').textContent=mode.label
  entry.querySelector('kbd').textContent=mode.key
  entry.title=(mode.title||mode.label)+' · '+mode.key+' · '+mode.description
  entry.setAttribute('aria-label',entry.title)
  press(tool('chord'),add)
  for(const [id,dots] of [['dot','.'],['doubleDot','..']]){
    press(tool(id),rhythmOnly()?dots===rhythmDots:d===d.split('.')[0]+dots)
    if(!input&&selected?.durationTicks)tool(id).disabled=true
  }
  press(tool('tie'),selected?.tied)
  press(tool('rest'),rhythmOnly()?rhythmRest:!input&&available&&!pitch)
  press(tool('flat'),pitch?.alter==='f')
  press(tool('sharp'),pitch?.alter==='s')
  press(tool('alterations'),pitch?.alter.length===2||selected?.headMarks[head]?.suffix)
  for(const b of $('noteValues').children)press(b,b.dataset.value===d.split('.')[0])
  if(!input&&selected?.alternating){
    for(const b of $('noteValues').children)b.disabled=true
    for(const id of ['tie','tieOptions','headTie','rest','tuplet','division','graces','beams'])tool(id).disabled=true
    tool('delete').disabled=!selected.chord
  }
  if((selected?.voiceLimited||selected?.tupletGraces)&&!input&&!object){
    for(const b of $('noteValues').children)b.disabled=true
    for(const id of ['tie','tieOptions','headTie','tieScope','delete','chord','dot','doubleDot','rest','division','beams','restVisibility'])
      tool(id).disabled=true
    tool('tuplet').disabled||=!selected.tuplet
  }
  if(repitching()||rhythmOnly())tool('chord').disabled=true
  if(repitching()){
    for(const b of $('noteValues').children)b.disabled=true
    for(const id of ['rest','dot','doubleDot','tie','headTie'])tool(id).disabled=true
  }
  if(object)for(const b of strip.querySelectorAll('#noteValues button,.marks button,.accidentals button'))b.disabled=true
  $('dynamic').value=selected?.dynamic||''
  tool('beams').hidden=!selected||!beamable(selected)
  tool('phraseBeams').disabled=!available||!range.some(beamable)||range[0]?.bar!==range.at(-1)?.bar
  tool('phraseMarkings').disabled=!available||!range.some(e=>e.pitches.length)
  tool('filterPitches').disabled=!available||!range.some(e=>e.pitches.length||printedRest(e))
  tool('phraseLines').disabled=!available||range.length<2
  tool('commonTies').disabled=!available||!range.slice(0,-1).some(e=>commonHeads(e).length)
  tool('phraseRepeat').disabled=!available||!range[0]?.repeat
  tool('slur').disabled=!available||range.filter(e=>e.pitches.length).length<2
  for(const id of ['crescendo','decrescendo'])tool(id).disabled=!available||range.length<2
  press(tool('markings'),selected?.postMarks.some(m=>['articulation','glissando','alternating','tremolo','arpeggio','breath','laissezVibrer'].includes(m?.kind)))
  press(tool('harmony'),selected?.postMarks.some(m=>m?.kind==='harmony'))
  press(tool('text'),selected?.postMarks.some(m=>m?.kind==='text'))
  if(selected?.postMarks.filter(m=>m?.kind==='dynamic').length>1){
    $('dynamic').disabled=true
    $('dynamic').value=''
  }
  const hit=drums&&!!selected.drums.length
  if(drums){
    for(const id of ['delete','chord','up','down','markings'])tool(id).disabled=!available||!hit
    $('dynamic').disabled||=!hit
    $('voice').disabled=true
    press(tool('rest'),!input&&available&&!hit)
  }
  describeKeyboard(drums)
  const name=$('noteName')
  name.replaceChildren()
  name.classList.toggle('writtenPitch',!!selected?.sounding?.[head])
  if(selected){
    const drum=hit&&drumInfo(selected.drums[head])
    const value=drum?t(drum.de,drum.en):pitchLabel(currentPitch())||t('Pause','Rest')
    const sounding=selected.sounding?.[head]
    const description=sounding?value+t(' · klingt ',' · sounds ')+pitchLabel(sounding):value
    if(sounding)name.append(el('strong','',value),el('small','',t('klingt ','sounds ')+pitchLabel(sounding)))
    else name.append(t('Takt ','Bar ')+selected.bar,el('strong','',value))
    name.title=selected.stream+'.'+selected.bar+' · '+(selected.index+1)+' · '+description
    if(selected.voiceLimited)name.title+=t(' · Stimme ',' · Voice ')+selected.voice
    if(selected.voiceLimited||selected.tupletGraces)name.title+=t(' · Rhythmus in score.ly bearbeiten',' · Edit rhythm in score.ly')
    name.setAttribute('aria-label',description+' · '+positionLabel(selected,doc.summary)+t(' · Auswahl öffnen',' · Show choices'))
  }else name.textContent=index?t('Note wählen','Pick a note'):'…'
  locate(ring,mark||block||picks.length?null:selected,head)
  locate(caret,input?target():null,repitching()?attack()?.head:0,undefined,entryPoint(target())?.x)
  if(picks.length){drawPicks();return}
  if(scroll) (input&&target()?caret:ring).scrollIntoView({block:'nearest',inline:'nearest'})
}
function focus(event,h=0,extendSelection=false,item=null,list=[]){
  picks=list
  midi.reset()
  block=null
  staffAim=null
  chainScope=false
  startAt=0
  if(extendSelection&&selected&&event!==selected&&!event?.drums){
    if(!phraseBetween(anchor||selected,event).length){
      flag(t('Wähle die Phrase innerhalb derselben Stimme.','Select a phrase in the same voice.'))
      return
    }
    anchor=anchor||selected
    if(anchor===event)anchor=null
    input=false
  }else anchor=null
  mark=item
  if(item||anchor||!event?.pitches.length)fingers=false
  if(mark)input=false
  extend=false
  selected=event
  if(!keyboardOpen())midi.stop()
  if(input&&event?.tuplet)duration=event.duration
  head=event?.heads[h]?h:0
  advance=add=false
  flag()
  clearHover()
  draw(true)
  if(event)onSelect?.(event.box.n,item?.role==='grace'?[unpack(item.value).midi]:
    !item&&event.drums?.[head]?[drumInfo(event.drums[head]).midi]:[],!!event.drums)
}
function messageForEnd(){
  if(repitching())return t('Kein weiterer Ton in dieser Stimme. Wähle eine andere Stelle.','No further note in this voice. Choose another position.')
  return t('Keine weitere Eingabestelle. Wähle eine Note oder hänge einen Takt an.',
    'No further input position. Select a note or append a measure.')
}

// Bind the event index to the exact source hash and the current set of pages.
// A project switch, an external save or a failed edit discards queued keystrokes.
function rebuild(focusPoint,bar,streams){
  const snapshot=doc
  index=null
  const source=doc.partEvents?Promise.resolve(doc.partEvents):api.editEvents({file:doc.file,hash:doc.hash}).then(JSON.parse)
  const task=source.then(events=>{
    if(snapshot!==doc||!isValid||task!==loading)return
    index=makeIndex(snapshot,events)
    grid=barGrid(snapshot.summary,index,events[0]?.hiddenRests)
    if(!active())return
    let next=focusPoint?index.byID.get(eventID(focusPoint)):index.ordered.find(e=>
      (bar==null||e.box.k===bar)&&(!streams||streams.includes(e.stream)))
    if(focusPoint?.beat!=null){
      const {stream,bar,beat,voice}=focusPoint
      const step=atBeat(index.ordered.filter(e=>e.stream===stream&&e.bar===bar),beat,voice)
      if(step){
        next=step.event
        staffAim={...step,voice}
      }
    }
    // Undoing input inside a full-bar rest removes the inserted note's index.
    // Restore the full-bar rest, without guessing at any other staff or bar.
    if(!next&&focusPoint?.priorVoice===1){
      const rest=index.byID.get(eventID({...focusPoint,index:0}))
      if(rest?.fullRest&&!rest.voiceCount)next=rest
    }
    selected=next
    head=next?.heads[focusPoint?.head]?focusPoint.head:0
    if(next&&focusPoint?.rangeAnchor){
      const start=index.byID.get(focusPoint.rangeAnchor)
      if(start&&start!==next&&phraseBetween(start,next).length)anchor=start
    }
    if(next&&input&&focusPoint?.entry){
      advance=focusPoint.entry.advance
      duration=focusPoint.entry.duration
      entryMode=focusPoint.entry.entryMode
      rhythmRest=focusPoint.entry.rhythmRest
      rhythmDots=focusPoint.entry.rhythmDots
      restTarget=target()
      startAt=focusPoint.entry.offset||0
      if(startAt&&restTarget)staffAim={event:restTarget,onset:restTarget.onset+startAt,offset:startAt}
    }
    if(!next){
      advance=false
      flag(t('Für diese Stelle nutze den Quelltext über ‹/› oder wähle eine andere Note.',
        'Edit this passage via ‹/› or choose another note.'))
    }
    if(!writing)draw(true)
  }).catch(e=>{
    if(snapshot!==doc||task!==loading||!active())return
    index=selected=null
    epoch++
    flag(errorText(e))
    draw()
  })
  loading=task
}
export function reset(){
  markFamily=null
  picks=[]
  harmonyStaff=null
  midi.stop()
  closeSelectionMenu()
  historyFocus.clear()
  trail.clear()
  staffAim=null
  epoch++
  writing?.resolve()
  writing=null
  flag()
  cancelDrag()
  mark=anchor=clipboard=null
  extend=false
  doc=index=selected=loading=grid=block=null
  isValid=advance=input=add=fingers=chainScope=false
  duration='4'
  strip.hidden=true
  draw()
}
export function invalidate({failed=false}={}){
  closeSelectionMenu()
  const sourceJump=$('sourceShow')
  if(sourceJump)sourceJump.disabled=true
  isValid=false
  cancelDrag()
  if(!writing||failed){epoch++;midi.reset()}
  if(failed)writing?.resolve()
  clearHover()
  draw()
}
export function ready(file,data,preview,audition,chordPreview){
  picks=[]
  closeSelectionMenu()
  cancelDrag()
  const oldHash=doc?.hash
  block=grid=null
  staffAim=null
  const previous=selected?{...address(selected),head,priorVoice:selected.voice||1}:null
  onSelect=preview
  previewTone=audition
  listenToChord=chordPreview
  mark=anchor=clipboard=null
  extend=false
  doc={file,hash:data.hash,source:data.source,pages:data.pages,summary:data.summary,
    partEvents:data.events,full:data.full,partId:data.partId,written:data.written}
  if(data.switched){
    markFamily=null
    epoch++
    midi.reset()
    input=advance=add=fingers=chainScope=false
    entryMode='input'
    flag()
  }
  isValid=typeof doc.source==='string'
  if(!data.editFocus){epoch++;midi.reset();advance=add=fingers=chainScope=false;flag()}
  selected=null
  if(!writing)draw()
  const remap=previous&&historyFocus.get([oldHash,data.hash,eventID(previous),previous.head].join('/'))
  if(isValid)rebuild(data.editFocus||remap||previous)
  writing?.resolve(loading)
}
function reveal(enableInput=false){
  select(null)
  strip.hidden=false
  input=enableInput
  pages.focus({preventScroll:true})
  flag()
}
function toggle(enableInput=false){
  if(writing)return
  epoch++
  if(active()){
    picks=[]
    midi.stop()
    strip.hidden=true
    input=add=advance=fingers=false
    mark=anchor=selected=block=null
    extend=false
    draw()
    return
  }
  if(!isValid)return
  const chosen=pages.querySelector('.bar.chosen')
  const streams=chosen&&doc.summary.parts[$('part').value]?.streams
  reveal(enableInput)
  if(index){
    const event=index.ordered.find(e=>(!chosen||e.box.k===+chosen.dataset.index)&&(!streams||streams.includes(e.stream)))
    focus(event)
    if(!event)flag(t('Öffne ‹/› oder wähle eine andere Stelle.','Open ‹/› or select another position.'))
    return
  }
  draw()
  rebuild(null,chosen?+chosen.dataset.index:null,streams)
}
$('editToggle').onclick=()=>toggle()
bindCredits({getDocument:()=>isValid&&!writing?doc:null,openEnsemble})
$('sourceToggle').onclick=async()=>{
  if(!isValid||writing)return
  const snapshot=doc
  if(!index)await loading
  if(snapshot!==doc||!isValid||writing||$('modal').open)return
  const original=index
  editSource(doc,{index,selected,head,mark,
    current:()=>snapshot===doc&&original===index&&isValid&&!writing,
    navigate:(event,h,item)=>{
      epoch++
      fingers=false
      reveal()
      if(item)showMark(item)
      else focus(event,h)
    }})
}

function address({stream,bar,index}){return {stream,bar,index}}
function enqueue(job){
  const current=epoch
  chain=chain.then(async()=>{
    await loading
    if(current!==epoch||!active()||!isValid)return
    await job()
  }).catch(e=>{
    if(epoch===current){epoch++;flag(errorText(e));draw()}
  })
}
// The notes a change asks for, known before it is checked and engraved. A
// large score takes a moment to redraw; the answer to a key must not wait.
function requestedKeys({action,operation,pitch,pitches,semitones},event,h){
  if(!event?.pitches||event.drums||operation||pitch==='r')return
  const notes=[...event.pitches]
  if(action==='input')return (pitches||[pitch]).map(p=>unpack(p).midi)
  if(action==='add')return [...notes,pitch].map(p=>unpack(p).midi)
  if(action==='pitch')return notes.map((p,i)=>unpack(i===h?pitch:p).midi)
  if(action==='transpose'&&notes[h])return notes.map((p,i)=>unpack(p).midi+(i===h?semitones:0))
}
async function commit(change,event=selected,h=head,retainCopy=false,quiet=false){
  const snapshot=doc, current=epoch
  const resizeRests=change.operation==='regroupRests'
  const partialVoice=change.action==='addVoice'&&!!change.end
  const placement=['place','move','exchange'].includes(change.operation)
  const transfer=['swapVoices','moveToVoice','copyDynamics'].includes(change.action)
  const structural=(change.action==='rehearsal'&&!!change.to)||change.action==='restVisibility'||change.action==='batchRestVisibility'||change.rebar||placement||resizeRests||transfer||!!block||['append','duplicateBar','insertBar','removeBar','pickup','tiedDuration','ensemble','bars','joinBars','splitBar'].includes(change.action)
  const drumStep=change.action==='drum'&&change.operation==='input'
  const headContinuation=change.action==='headTie'&&change.duration!==undefined
  const step=input&&(change.action==='input'||drumStep||headContinuation||(repitching()&&change.action==='pitch'))
  const origin=selected&&{...address(selected),head}
  const rangeStart=anchor?.id,rangeEnd=selected?.id,oldMark=mark,clip=clipboard
  const request=event?{...address(event),head:h,...entryOffset(event,change.action,change.pitch),...change}:change
  if(chainScope&&event===selected&&['add','delete','rest'].includes(change.action)&&wholeChain(event).length>1)
    request.scope='chain'
  if(origin&&anchor&&(resizeRests||partialVoice||change.action==='copyDynamics'))origin.rangeAnchor=anchor.id
  if(origin&&step)origin.entry={...entryState(),offset:event===target()?request.offset:0}
  const divideChord=change.action==='harmony'&&change.split
  const before=advance
  advance=input&&(step||(change.action==='tie'&&change.duration!=null)||
    (advance&&!structural))
  // Electron may deliver the invoke reply before or after the ready event.
  // Wait for this save's page index even when the source hash is unchanged.
  const receipt=writing=Promise.withResolvers()
  strip.setAttribute('aria-busy','true')
  $('sourceToggle').disabled=true
  clearHover()
  flag()
  const heard=quiet?null:requestedKeys(change,event,h)
  if(heard)onSelect?.(event.box.n,heard)
  try{
    const result=await api.edit({file:snapshot.file,hash:snapshot.hash,change:asDisplayed(snapshot,request)})
    await receipt.promise
    if(current!==epoch)return
    if(doc.hash!==result.hash||doc.file!==snapshot.file||!isValid)throw new Error(t('Partitur wurde geändert.','Score changed.'))
    if(change.action==='restVisibility'||change.action==='batchRestVisibility'){
      input=advance=false
      if(!change.visible&&change.action==='batchRestVisibility')
        flag(change.targets.length+t(change.targets.length===1?' Pause ausgeblendet':' Pausen ausgeblendet',
          change.targets.length===1?' rest hidden':' rests hidden')+t(' · ⇧ V zum Einblenden',' · Shift V to show'))
      else if(!change.visible)flag(t('Pause ausgeblendet · ⇧ V zum Einblenden','Rest hidden · ⇧ V to show'))
    }
    if(placement||transfer||resizeRests){
      input=advance=false
      if((placement||resizeRests)&&result.selectionEnd&&selected){
        const last=index.byID.get(eventID(result.selectionEnd))
        if(last&&last!==selected&&phraseBetween(selected,last).length){
          anchor=selected
          selected=last
          head=0
        }
      }
      if(retainCopy&&change.operation==='place')clipboard=result.clipboard||clip
    }
    if(step&&rhythmOnly()){
      duration=change.duration.split('.')[0]
      rhythmDots=''
    }
    // In step input the caret can move into another bar. Restore the
    // selection and insertion point only for this exact pair of revisions.
    if(origin&&selected&&snapshot.hash!==doc.hash&&(structural||step||headContinuation||divideChord||partialVoice)){
      const next={...address(selected),head}
      if(resizeRests&&anchor)next.rangeAnchor=anchor.id
      if(step)next.entry=entryState()
      for(const [a,b,from,to] of [[snapshot,doc,origin,next],[doc,snapshot,next,origin]]){
        historyFocus.set([a.hash,b.hash,eventID(from),from.head].join('/'),to)
        if(historyFocus.size>100)historyFocus.delete(historyFocus.keys().next().value)
      }
    }
    add=false
    // Chord entry extends a freshly split note. A separately entered
    // continuation or a different selection starts with a local edit instead.
    if(step)chainScope=(!!request.acrossBars||request.mode==='insert')&&selected?.bar!==event.bar&&wholeChain(selected).length>1
    else if(event?.id!==selected?.id||wholeChain(selected).length<2)chainScope=false
    if(change.action==='tiedDuration')input=false
    if(change.action==='append')clipboard=clip
    if(change.action==='pickup'&&change.value){
      if(!snapshot.summary.barLabels.includes('0'))input=true
      if(input&&selected?.freeRest)duration=selected.duration
    }else if(change.action==='tuplet'&&selected?.tuplet){
      input=true
      duration=selected.duration
      advance=!!selected.pitches.length
    }else if(change.action==='untuplet'&&selected){
      duration=selected.duration
      advance=false
    }else if(change.action==='addVoice'||change.action==='removeVoice'){
      advance=false
      if(change.action==='addVoice')input=true
    }else if(input&&advance&&target()?.tuplet&&target().tuplet.index===0){
      duration=target().duration
    }
    if(index&&rangeStart&&['range','commonTies'].includes(change.action)&&!placement&&!resizeRests&&change.operation!=='copy'){
      const a=index.byID.get(rangeStart),b=index.byID.get(rangeEnd)
      if(a&&b){anchor=a;selected=b;head=0}
    }
    if(change.action==='batchMarks'){
      const {markIndex}=change.targets[0]
      mark=change.value?index.marks[selected.page].find(m=>m.event===selected&&m.role===change.role&&m.markIndex===markIndex):null
    }else mark=restoredMark(index,selected,oldMark,change)
    if(selected)trail.record(snapshot.hash,doc.hash,selected,head,{
      mark:editedMark(index,selected,mark,change,head),
      written:doc.written,reset:change.rebar||request.mode==='insert'||transfer||
        ['ensemble','insertBar','removeBar','duplicateBar','bars','joinBars','splitBar'].includes(change.action)
    })
    if(fingers&&['fingering','headFingering'].includes(change.action)&&change.value){
      const next=fingerStep('next')
      if(next){selected=next.event;head=next.head}
      else flag(t('Letzte Note dieser Stimme erreicht.','Reached the last note of this voice.'))
    }
    if(selected){
      const sound=['pitch','add','input','transpose','delete'].includes(change.action)||
        (change.action==='accidental'&&unpack(event.pitches[h]).midi!==unpack(currentPitch()).midi)
      const hit=change.action==='drum'&&['input','add','replace','delete'].includes(change.operation)
      onSelect?.(selected.box.n,quiet||heard?[]:hit?drumKeys(selected):mark?.role==='grace'?[unpack(mark.value).midi]:
        sound?selected.pitches.map(p=>unpack(p).midi):[],!!selected.drums)
      if(input&&advance&&!target())(repitching()?toast:flag)(messageForEnd())
    }
  }catch(e){if(epoch===current)advance=before;throw e}
  finally{
    if(writing===receipt)writing=null
    strip.setAttribute('aria-busy','false')
    draw(current===epoch)
    if(current===epoch&&mark?.last&&(change.moveStart||change.moveEnd)){
      const edge=change.moveStart?'start':'end'
      pages.querySelector('.spanGrip[data-edge="'+edge+'"]')?.scrollIntoView({block:'nearest',inline:'nearest'})
    }
  }
}
function repitch(pitch,point=attack()){
  if(!point){flag(messageForEnd());return}
  return commit({action:'pitch',pitch},point.event,point.head)
}
function writePitch(step,asChord){
  if(repitching()){
    const point=attack()
    if(!point){flag(messageForEnd());return}
    const {event,head:h}=point
    const base=event.pitches[h]
    const reference=advance?currentPitch():base!==rhythmPitch(event)?base:null
    return repitch(letterPitch(step,event,reference,false),point)
  }
  if(rhythmOnly()){
    toast(t('Wähle einen Notenwert. Für die Melodie wechsle zu „Nur Tonhöhe“.','Choose a duration. Switch to Pitch only for the melody.'))
    return
  }
  const chord=(asChord||add)&&!!currentPitch()
  const e=chord?selected:target()
  if(!e){flag(messageForEnd());return}
  const h=e===selected?head:0
  let ref=chord?[...e.pitches].sort((a,b)=>unpack(b).midi-unpack(a).midi)[0]:e.pitches[h]
  if(!ref){
    let prev=e.prev
    while(prev&&!prev.pitches.length)prev=prev.prev
    ref=prev?.pitches[0]
  }
  const pitch=letterPitch(step,e,ref,chord)
  return commit({action:chord?'add':input?'input':'pitch',pitch,duration},e,h)
}
function setDuration(value){
  if(repitching())return
  if(rhythmOnly()){
    const event=target()
    if(!event){flag(messageForEnd());return}
    if(!event.freeRest&&!(event.tuplet&&!event.pitches.length&&!event.postMarks.length)){
      flag(t('Für den Rhythmus brauchst du freie Pausen. Zum Überschreiben wähle „Ersetzen“.','Rhythm input needs empty rests. Choose Replace to overwrite a note.'))
      return
    }
    const pitch=rhythmRest?'r':rhythmPitch(event)
    if(!pitch){flag(t('Wähle ein System mit Tonhöhenschlüssel.','Choose a staff with a pitched clef.'));return}
    return commit({action:'input',pitch,duration:value+rhythmDots},event,0)
  }
  if(input){duration=value;draw()}
  else if(selected?.drums)return commit({action:'drum',operation:'duration',duration:value})
  else if(selected)return commit({action:'duration',duration:value})
}
function nextPitch(event,side){
  let e=event?.[side]
  while(e&&!(e.drums??e.pitches).length)e=e[side]
  return e
}
function perHead(event){
  return event?.chord&&(fingerScope?fingerScope==='perHead':!event.fingering)
}
function fingerOrder(event,down=descending){
  const order=event.pitches.map((p,h)=>h).sort((a,b)=>unpack(event.pitches[a]).midi-unpack(event.pitches[b]).midi)
  return down?order.reverse():order
}
function fingerValue(){
  return perHead(selected)?selected.headMarks[head]?.fingering:selected?.fingering
}
function fingerStep(side){
  if(perHead(selected)){
    const order=fingerOrder(selected)
    const h=order[order.indexOf(head)+(side==='next'?1:-1)]
    if(h!=null)return {event:selected,head:h}
  }
  const event=nextPitch(selected,side)
  if(event)return {event,head:perHead(event)?fingerOrder(event).at(side==='next'?0:-1):0}
}
function drawFingers(){
  const available=isValid&&!!currentPitch()
  const single=perHead(selected),digit=fingerValue()
  $('fingerScope').hidden=!selected?.chord
  const order=tool('fingerOrder')
  order.hidden=!single
  order.textContent=descending?t('Hoch ↓ tief','High ↓ low'):t('Tief ↑ hoch','Low ↑ high')
  press(tool('perHead'),single)
  press(tool('perChord'),!single)
  const label=single?pitchLabel(currentPitch()):selected?.pitches.map(pitchLabel).join(' ')
  $('fingerStatus').textContent=selected?t('Takt ','Bar ')+selected.bar+' · '+label:'…'
  $('fingerHint').textContent=single?t('Ton ','Pitch ')+(fingerOrder(selected).indexOf(head)+1)+' / '+selected.pitches.length:
    t('Ziffer setzt und geht weiter','Enter a digit to advance')
  tool('fingerPrev').disabled=!available||!fingerStep('prev')
  tool('fingerNext').disabled=!available||!fingerStep('next')
  tool('fingerClear').disabled=!available||!digit
  for(const button of $('fingerDigits').querySelectorAll('button')){
    button.disabled=!available
    press(button,button.dataset.finger===digit)
  }
}
function setFinger(value){
  if(mark?.role==='fingering'&&mark.editable)
    return commit({action:'fingering',value,markIndex:mark.markIndex},mark.event,0)
  if(fingers&&currentPitch()&&(value||fingerValue()))
    return commit({action:perHead(selected)?'headFingering':'fingering',value})
}
function showMark(item){
  pages.focus({preventScroll:true})
  focus(item.event,item.headIndex??0,false,item)
  pages.children[item.page]?.querySelector('.markBox')?.scrollIntoView({block:'nearest',inline:'nearest'})
}
let markFamily=null
const markFilter=()=>({scope:$('markScope').value,exact:$('markExact').checked})
function clearMarkFilter(){
  $('markScope').value='score'
  $('markExact').checked=false
}
function updateMarkFilter(){
  if(!mark||!index)return
  if(markFamily!==mark.role)clearMarkFilter()
  markFamily=mark.role
  const canMatch=markingValue(mark)!=null
  $('markExactLabel').hidden=!canMatch
  if(!canMatch)$('markExact').checked=false
  const filter=markFilter(),filtered=filter.scope!=='score'||filter.exact
  const matches=relatedMarks(index,mark,filter),rank=matches.indexOf(mark)
  const counter=$('markRank')
  $('markBrowse').hidden=rank<0||(!filtered&&matches.length<2)
  counter.textContent=rank<0?'':(rank+1)+'/'+matches.length
  counter.classList.toggle('filtered',filtered)
  counter.title=[t('Zeichen filtern','Filter markings'),$('markScope').selectedOptions[0]?.text,
    filter.exact&&t('Nur gleicher Wert','Same value only')].filter(Boolean).join(' · ')
  counter.setAttribute('aria-label',counter.textContent+' · '+counter.title)
  $('markReset').disabled=!filtered
  tool('likePrev').disabled=!isValid||rank<=0
  tool('likeNext').disabled=!isValid||rank<0||rank===matches.length-1
}
$('markScope').onchange=$('markExact').onchange=updateMarkFilter
$('markReset').onclick=()=>{
  clearMarkFilter()
  updateMarkFilter()
  $('markOptions').hidePopover()
  pages.focus({preventScroll:true})
}
function browseMark(step){
  if(input||fingers||block||picks.length||anchor||!selected)return
  if(!mark){
    const attached=objectsFor(index,{event:selected,head}).filter(({mark:m})=>{
      if(!m||m.signature)return false
      if(m.event===selected)return m.headIndex==null||m.headIndex===head
      if(m.last===selected)return true
      return m.role==='tie'&&selected.prev===m.event&&m.event.pitches[m.headIndex??0]===selected.pitches[head]
    })
    if(!attached.length)return flag(t('An dieser Stelle ist kein Spielzeichen.','No marking at this position.'))
    if(attached.length===1)return showMark(attached[0].mark)
    return offerSelection(null,step<0?attached.reverse():attached)
  }
  const list=relatedMarks(index,mark,markFilter()),at=list.indexOf(mark)
  if(at>=0&&list[at+step])showMark(list[at+step])
}
function drawMark(){
  const {role,event,last,editable}=mark
  updateMarkFilter()
  const select=$('markValue')
  $('markName').textContent=role==='grace'
    ?t('Vorschlag ','Grace note ')+(mark.markIndex+1)+'/'+event.grace.notes.length+' · '+pitchLabel(mark.value)
    :markName(mark)+' · '+t('Takt ','Bar ')+event.bar+(last&&last.bar!==event.bar?'–'+last.bar:'')
  const ending=role==='repeat'&&/\/e(\d+)$/.exec(mark.anchor.a)
  if(ending){
    const n=Number(ending[1]),{endings,end}=event.repeat
    const first=endings[n],final=endings[n+1]?String(Number(endings[n+1])-1):end
    $('markName').textContent=t((n+1)+'. Klammer','Ending '+(n+1))+' · '+
      (first===final?t('Takt ','Bar ')+first:t('Takte ','Bars ')+first+'–'+final)
  }
  const local=mark.headIndex!=null
  if(local)$('markName').textContent+=' · '+pitchLabel(event.pitches[mark.headIndex])
  const movable=movableMark(mark)
  tool('changeHarmony').hidden=role!=='harmony'||!editable
  tool('changeText').hidden=role!=='text'||!editable
  tool('changeGraces').hidden=role!=='grace'
  tool('changeLyrics').hidden=role!=='lyric'
  tool('editTie').hidden=role!=='tie'||!editable
  tool('beamGroup').hidden=role!=='beam'
  tool('changeSignature').hidden=!mark.signature
  if(mark.signature){
    const b=tool('changeSignature')
    b.textContent=signatureValue(mark)
    b.title=editable?t('Ändern · Enter','Edit · Enter'):t('Anzeigen · Enter','View · Enter')
  }
  if(['text','harmony'].includes(role)&&editable){
    $('markName').textContent+=' · '+mark.value
  }
  $('markName').title=$('markName').textContent
  $('markName').setAttribute('aria-label',$('markName').title+' · '+positionLabel(mark,doc.summary)+t(' · Auswahl öffnen',' · Show choices'))
  $('markHint').textContent=mark.atBeat&&event.beatTempo.readOnly?t('In der Partitur ändern','Edit in full score')
    :role==='tuplet'&&event.tupletFromSpacer?t('Beginn mit unsichtbarer Pause · In score.ly bearbeiten','Starts on a spacer · Edit in score.ly')
    :role==='tuplet'&&event.tupletGraces?t('Für Rhythmusänderungen zuerst Vorschläge entfernen','Remove grace notes before changing rhythm')
    :!editable?t('Im Quelltext bearbeiten','Edit in source')
    :role==='rehearsal'?t('Ziehen oder ← → · Tauschen mit Alt-Ziehen oder ⇧ ← →',
      'Drag or ← → · Exchange with Alt-drag or Shift ← →')
    :mark.signature?t('Doppelklick oder Enter zum Ändern','Double-click or Enter to edit')
    :role==='beam'?mark.manual?t('Manuell gruppiert','Manual group'):t('Automatisch gruppiert','Automatic group')
    :['text','harmony'].includes(role)?t('Doppelklick zum Ändern · ← → versetzen','Double-click to edit · ← → to move')
    :role==='grace'?t('Tonhöhe ↑ ↓ · Gruppe ändern mit Enter','Pitch ↑ ↓ · Edit group with Enter')
    :role==='lyric'?t('Silbe ändern mit Enter · ← → blättern','Enter to edit · ← → to navigate')
    :role==='tie'?local?t('⌫ löst nur diesen Ton','⌫ unties only this pitch'):t('Doppelklick oder Enter zum Ändern','Double-click or Enter to edit')
    :local?t('Auf Ton ziehen · Alt tauscht','Drag to a pitch · Alt to swap')
    :role==='tuplet'?event.tuplet.actual+t(' im Wert von ',' in the time of ')+event.tuplet.normal
    :last?t('Anfang ⇧ ← →  ·  Ende ← →','Start ⇧ ← →  ·  End ← →')
    :sharedTransition(mark)?t('Mit beiden Gabeln verschieben · ← →','Move with both hairpins · ← →')
    :role==='dynamic'&&!event.drums?t('Auf Note oder Pause ziehen · ← →','Drag to a note or rest · ← →')
    :movable?t('Auf eine Note ziehen oder ← →','Drag to a note or use ← →')
    :role==='glissando'?t('Führt zur nächsten Note','Connects to the next note')
    :role==='breath'?t('Nach dieser Position','After this event')
    :role==='alternating'?(event.alternating.count*2)+t(' Anschläge',' strokes')
    :role==='tremolo'?t('Unterteilung wählen','Choose a subdivision')
    :role==='laissezVibrer'?t('Ausklingen lassen','Let ring')
    :event.pitches.length>1?t('Gilt für den Akkord','Applies to the chord'):t('Verbindet gleiche Tonhöhen','Joins matching pitches')
  select.hidden=!['dynamic','articulation','fingering','breath','alternating','tremolo','grace'].includes(role)||!editable
  if(!select.hidden){
    const options=role==='fingering'?digits.map(d=>new Option(d,d)):role==='articulation'?articulationOptions():
      role==='grace'?values.flatMap(base=>['','.','..'].map(d=>new Option('1/'+base+d,base+d))):
      role==='breath'?[new Option(t('Atemzeichen','Breath mark'),'breathe'),new Option(t('Zäsur','Caesura'),'caesura')]:
      role==='alternating'?alternatingValues(event).map(n=>new Option('1/'+n,n)):
      role==='tremolo'?[8,16,32,64,128,256,512,1024,2048].filter(n=>n>parseInt(event.duration,10)&&(n<=256||n===Number(mark.value)))
        .map(n=>new Option('1/'+n,String(n))):
      Array.from($('dynamic').options).slice(1).map(o=>new Option(o.text,o.value))
    select.replaceChildren(...options)
    select.value=role==='grace'?event.grace.notes[mark.markIndex].duration:mark.value
  }
  $('markPlacement').hidden=!oppositeSide(mark)
  if(!$('markPlacement').hidden){
    const side=$('markSide')
    side.replaceChildren(new Option(t('Automatisch','Automatic'),'auto'),new Option(t('Oben','Above'),'up'),
      new Option(t('Unten','Below'),'down'))
    side.value=mark.direction||'auto'
  }
  const target=$('fingerTarget')
  target.hidden=role!=='fingering'||!local||!editable
  if(!target.hidden){
    target.replaceChildren(...fingerOrder(event,true).map(h=>{
      const dest=fingerDestination(mark,event,h),note=pitchLabel(event.pitches[h])
      const label=!dest?note:dest.swap?t('Mit '+note+' tauschen','Swap with '+note):t('Nach ','Move to ')+note
      return new Option(label,String(h))
    }))
    target.value=String(mark.headIndex)
  }
  tool('reverse').hidden=role!=='hairpin'||!editable
  $('hairpinLevels').hidden=role!=='hairpin'||!editable
  if(!$('hairpinLevels').hidden){
    $('hairpinFrom').value=event.dynamic
    $('hairpinTo').value=last.dynamic
    changeIcon($('hairpinLevels').querySelector('span'),mark.operation==='crescendo'?'cresc':'dim')
  }
  const erase=tool('eraseMark')
  erase.hidden=role==='tuplet'||(mark.signature&&!mark.removable)
  const label=role==='alternating'?t('Auflösen','Dissolve'):role==='repeat'?t('Wiederholung entfernen','Remove repeat')
    :role==='beam'?mark.manual?t('Automatisch','Automatic'):t('Trennen','Separate')
    :t('Entfernen','Remove')
  erase.querySelector('.caption').textContent=label
  erase.title=(role==='repeat'?t('Ganze Wiederholung mit allen Klammern entfernen','Remove the entire repeat and all endings')
    :role==='beam'?label:t('Nur dieses Zeichen entfernen','Remove only this marking'))+' · ⌫'
  erase.setAttribute('aria-label',erase.title)
  tool('untuplet').hidden=role!=='tuplet'||!editable||!!mark.event.tupletGraces
  tool('regroup').hidden=role!=='tuplet'||!editable||!!mark.event.tupletGraces
  tool('similar').hidden=!!selected?.drums||!editable||!['dynamic','articulation','fingering'].includes(role)
  tool('copyDynamics').hidden=!editable||!!event.drums||!['dynamic','hairpin'].includes(role)||
    !index.ordered.some(e=>!e.drums&&e.stream!==event.stream)
  erase.disabled=!isValid||!editable
  for(const id of ['markPrev','markNext']){
    const button=tool(id),previous=id==='markPrev'
    button.hidden=!movable||local
    const to=!button.hidden&&isValid&&nearMark(previous?'prev':'next')
    button.disabled=!to
    const arrow=previous?'←':'→'
    button.title=role==='rehearsal'&&to?(to.swap
      ?t('Mit „'+to.label+'“ tauschen · ⇧ '+arrow,'Exchange with “'+to.label+'” · Shift '+arrow)
      :t('Zu Takt ','Move to bar ')+to.event.bar+' · '+arrow):t(...button.dataset.tip.split('|'))
    button.setAttribute('aria-label',button.title)
  }
}
function nearMark(side,edge='end'){
  if(!mark)return
  if(mark.role==='rehearsal')return rehearsalStep(index,mark,side==='prev'?-1:1)
  const origin=edge==='start'?mark.event:mark.last||mark.event
  const allowRest=['text','harmony','pedal','hairpin'].includes(mark.role)||mark.role==='dynamic'&&!origin.drums
  const e=allowRest?origin[side]:nextPitch(origin,side)
  if(acceptsMark(mark,e,edge))return e
}
function editMark(id,dest,{edge='end',shift=false}={}){
  if(!mark?.editable)return
  const {event,role,operation,last}=mark
  if(id==='flipMark'){
    const direction=dest||oppositeSide(mark)
    if(direction)return commit({action:role,markIndex:mark.markIndex,direction},event,mark.headIndex??0)
    return
  }
  if(role==='fingering'&&dest?.event){
    const {event:to,head:h,swap}=dest
    return commit({action:role,markIndex:mark.markIndex,to:{...address(to),head:h},...(swap&&{swap})},event,mark.headIndex??0)
  }
  if(role==='rehearsal'&&id!=='eraseMark'){
    if(id==='markPrev'||id==='markNext'){
      dest=nearMark(id==='markPrev'?'prev':'next')
      if(dest?.swap&&!shift)return flag(t('Am Ziel steht „'+dest.label+'“. Mit ⇧ und Pfeiltaste tauschen.',
        'The destination contains “'+dest.label+'”. Use Shift and an arrow key to exchange.'))
      if(!dest?.swap&&shift)return flag(t('Zum Tauschen müssen beide Takte ein Probenzeichen haben.',
        'Both bars need a rehearsal mark to exchange.'))
    }
    if(dest?.event)return commit({action:role,to:{bar:dest.event.bar},...(dest.swap&&{exchange:true})},event,0)
    return
  }
  if(mark.signature){
    if(id==='eraseMark'&&mark.removable)return applySignature(removal(role,mark.atBeat),event,0)
    return
  }
  if(role==='tuplet'){
    if(id==='untuplet'||id==='eraseMark'){
      if(event.tupletGraces)return flag(t('Entferne zuerst die Vorschläge in den Teilungen dieses Takts.',
        'Remove the grace notes inside tuplets in this bar first.'))
      return commit({action:'untuplet'},event,0)
    }
    return
  }
  if(role==='lyric'){
    if(id==='eraseMark')return commit({action:'lyrics',value:'',verse:mark.verse},event,0)
    if(id==='markPrev'||id==='markNext'){
      const step=id==='markPrev'?-1:1
      const positions=event.lyrics.notes
      for(let i=event.lyricIndex+step;positions[i];i+=step){
        const next=positions[i]
        const symbol=index.marks[next.page].find(m=>m.role==='lyric'&&m.event===next&&m.verse===mark.verse)
        if(symbol){focus(next,0,false,symbol);break}
      }
    }
    return
  }
  if(role==='beam'){
    if(id==='eraseMark')return commit({action:'range',operation:mark.manual?'unbeam':'noBeam',end:address(last)},event,0)
    return
  }
  if(id==='eraseMark'&&role==='tie')return commit({action:mark.headIndex==null?'tie':'headTie'},event,mark.headIndex??0)
  if(role==='tie')return
  if(id==='markPrev'||id==='markNext')dest=nearMark(id==='markPrev'?'prev':'next',edge)
  if(dest&&!acceptsMark(mark,dest,edge))return
  if(!dest&&id!=='eraseMark'&&id!=='reverse')return
  if(last){
    const op=id==='reverse'?(operation==='crescendo'?'decrescendo':'crescendo'):operation
    const request={action:'range',operation:op,end:address(last)}
    if(dest)request[edge==='start'?'moveStart':'moveEnd']=address(dest)
    return commit(request,event,0)
  }
  if(dest&&sharedTransition(mark)){
    return commit({action:'moveHairpinTransition',markIndex:mark.markIndex,from:mark.value,to:address(dest)},event,0)
  }
  return commit({action:role,markIndex:mark.markIndex,...(dest?{to:address(dest)}:{value:''})},event,0)
}
// Inserting a dynamic before a hairpin can change its mark number.
// Resolve the shape from the fresh engraved start and end.
function findHairpin(start,end){
  const first=index?.byID.get(start)
  return first&&index.marks[first.page].find(m=>m.role==='hairpin'&&m.editable&&m.event===first&&(!end||m.last?.id===end))
}
for(const control of [$('hairpinFrom'),$('hairpinTo')])control.onchange=()=>{
  const shape=mark,value=control.value
  pages.focus({preventScroll:true})
  enqueue(async()=>{
    if(!shape||shape!==mark||shape.role!=='hairpin'||!shape.editable)return
    const event=control.id==='hairpinFrom'?shape.event:shape.last
    const revision=epoch
    await commit({action:'dynamic',value},event,0)
    if(revision!==epoch)return
    const updated=findHairpin(shape.event.id,shape.last.id)
    if(updated)focus(updated.event,0,false,updated)
  })
}

async function startHairpin(operation){
  const start=selected,existing=findHairpin(start.id)
  if(existing){
    focus(start,0,false,existing)
    if(existing.operation!==operation)return editMark('reverse')
    return
  }
  if(!start.next)return flag(t('Für das Ende fehlt eine weitere Note oder Pause.','Select a position followed by another note or rest.'))
  const revision=epoch
  await commit({action:'range',operation,end:address(start.next)},start,0)
  if(revision!==epoch)return
  const created=findHairpin(start.id,start.next.id)
  if(created)focus(created.event,0,false,created)
}

for(const control of [$('markSide'),$('fingerTarget')])control.onchange=()=>{
  const item=mark,value=control.value
  pages.focus({preventScroll:true})
  enqueue(()=>{
    if(!item||item!==mark)return
    if(control.id==='markSide')return editMark('flipMark',value)
    const dest=fingerDestination(item,item.event,Number(value))
    if(dest)return editMark('move',dest)
  })
}
$('markValue').onchange=e=>{
  const value=e.target.value,item=mark
  pages.focus({preventScroll:true})
  enqueue(()=>{
    if(mark!==item||!item?.editable)return
    if(item.role==='grace')return updateGrace({duration:value})
    return commit({action:item.role,markIndex:item.markIndex,value},item.event,0)
  })
}
function lyricDialog(){
  if(selected?.drums)return
  if(!selected?.lyrics||anchor||fingers||(mark&&mark.role!=='lyric'))return
  const event=selected,snapshot=index
  chooseLyrics(event,mark,change=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{if(index===snapshot&&selected===event)return commit(change,event,head)})
  },midi=>previewTone?.(midi))
}
function graceDialog(){
  if(selected?.drums)return
  if(!selected||anchor||fingers||(mark&&mark.role!=='grace')||tool('graces').disabled)return
  const event=selected,snapshot=index,current=doc,originalHead=head
  const valid=()=>doc===current&&index===snapshot&&selected===event&&isValid&&active()
  const check=async change=>{
    if(!valid())throw new Error(t('Partitur wurde geändert.','Score changed.'))
    const request={...address(event),head:originalHead,...change}
    try{
      await api.previewEdit({file:current.file,hash:current.hash,change:asDisplayed(current,request)})
    }catch(e){throw new Error(errorText(e))}
    if(!valid())throw new Error(t('Partitur wurde geändert.','Score changed.'))
  }
  chooseGraces(event,mark?.markIndex??0,change=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{if(valid())return commit(change,event,originalHead)})
  },midi=>previewTone?.(midi),event.voiceCount||event.tuplet?check:null)
}
function updateGrace(change){
  if(mark?.role!=='grace')return
  const {event,markIndex}=mark,{kind,notes}=event.grace
  const updated=notes.slice()
  if(!change)updated.splice(markIndex,1)
  else updated[markIndex]={...notes[markIndex],...change}
  return commit(updated.length?{action:'grace',kind,notes:updated}:{action:'grace',remove:true},event,0)
}
function graceKey(id,octave){
  const {event,markIndex,value}=mark
  if(id==='eraseMark'||id==='delete')return updateGrace()
  if(id==='prev'||id==='next'){
    const n=markIndex+(id==='prev'?-1:1)
    const adjacent=index.marks[event.page].find(m=>m.role==='grace'&&m.event===event&&m.markIndex===n)
    if(adjacent||id==='next')focus(event,0,false,adjacent||null)
  }
  if(id==='up'||id==='down'){
    const delta=(id==='up'?1:-1)*(octave?12:1)
    const midi=unpack(value).midi+delta
    if(midi>=21&&midi<=108)return updateGrace({pitch:pianoPitch(midi,event.key)})
  }
}
// A cut is an address on this exact revision. Moving the source and writing
// the destination happen in one guarded edit, only after confirmation.
// A sign can close one hairpin and open the next. Include the whole
// connected sequence only for a direct click, never enlarge a user range.
function dynamicChain(point){
  let first=point,last=point
  while(first.hairpinArrival)first=first.hairpinArrival
  while(last.hairpinEnd){
    const next=index.byID.get(eventID({...last.hairpinEnd,stream:last.stream}))
    if(!next||next===last)return []
    last=next
  }
  return phraseBetween(first,last)
}
async function transform(tab,options=false,ratio){
  const exchange=tab==='exchange',pasting=tab==='paste'||exchange,repeat=tab==='repeatMusic'
  if(pasting&&!clipboard){flag(t('Kopiere zuerst eine Auswahl.','Copy a selection first.'));return}
  const current=doc,origin=selected,start=anchor,originalHead=head,item=mark
  const valid=()=>doc===current&&isValid&&active()&&selected===origin&&anchor===start&&item===mark
  const events=pasting?phraseBetween(index.byID.get(eventID(clipboard)),index.byID.get(eventID(clipboard.end))):
    anchor?phrase():tab==='dynamics'?dynamicChain(selected):[selected]
  if(item?.role==='tuplet'){
    if(item.event.tupletFromSpacer)return flag(t('Bearbeite diese Gruppe in score.ly.','Edit this group in score.ly.'))
    while(events.length<selected.tuplet.count&&events.at(-1).next)events.push(events.at(-1).next)
  }
  if(!events.length)return
  const first=events[0],last=events.at(-1),cut=pasting&&clipboard.cut
  if(pasting)$('toast').hidden=true
  const initial=pasting?target():repeat?last.next:null
  if((pasting||repeat)&&!initial){flag(messageForEnd());return}
  if(pasting&&first.stream===initial.stream&&(first.voice||1)!==(initial.voice||1)){
    flag(t('Wähle ein Ziel in derselben Stimme oder in einer anderen Notenzeile.',
      'Choose a destination in the same voice or on another staff.'))
    return
  }
  const offset=pasting&&input?startAt:0
  async function check(request){
    if(!valid())throw new Error(t('Wähle die Passage in der aktuellen Fassung erneut.','Select the passage again in the current revision.'))
    if(first===last&&!request.to)request={...request,head:originalHead}
    const render=change=>api.previewEdit({file:current.file,hash:current.hash,change:asDisplayed(current,change)})
    return busy(t('Prüfe Notensatz …','Checking score…'),async()=>{
      let candidate,change=request
      try{candidate=await render(change)}
      catch(e){
        const partial=e.message==='The destination ends inside a note.'
        if(change.operation==='exchange'||change.action==='copyDynamics'||!change.to||(!partial&&e.message!=='The destination contains music or markings.')||!valid())throw e
        change={...request,replace:true,...(partial?{retainEnd:true}:{})}
        candidate=await render(change)
      }
      if(valid())return {candidate,change}
    })
  }
  const save=change=>{
    if(!valid()){flag(t('Die Partitur hat sich geändert.','The score changed.'));return}
    pages.focus({preventScroll:true})
    return commit(change,null,0,pasting&&!cut)
  }
  const apply=change=>enqueue(()=>save(change))
  const back=()=>{if(valid())passageDialog({current,index,events,tab,initial,cut,offset,ratio,check,apply,errorText})}
  if(!initial||options)return back()
  const to=address(initial)
  if(offset)to.offset=offset
  const request={action:'range',operation:exchange?'exchange':cut?'move':'place',...address(first),end:address(last),to}
  const result=await check(request)
  if(!result||!valid()||$('modal').open)return
  if(!exchange&&!cut&&!result.change.replace)return save(result.change)
  const description=exchange?exchangeLabel(first,initial,offset,current.summary):
    (cut?t('Verschieben','Move'):repeat?t('Wiederholen','Repeat'):t('Einsetzen','Paste'))+' · '+positionLabel(initial,current.summary)
  showPassagePreview({current:current.full??current,...result,description,back,apply:()=>apply(result.change)})
}

function similarDialog(){
  if(selected?.drums)return
  const current=doc,item=mark,origin=selected,group=phrase()
  if(item&&tool('similar').hidden)return
  const point=group.length?{event:group.find(e=>e.pitches.length)||group.find(printedRest),head:0}:{event:origin,head}
  const rests=!item&&printedRest(point.event)
  if(!item&&!rests&&!point.event?.pitches.length){
    flag(t('Wähle eine Note oder eine freie Pause.','Select a note or an unmarked rest.'));return
  }
  const range=group.length?[group[0],group.at(-1)]:undefined
  const list=picks
  const valid=()=>doc===current&&isValid&&active()&&item===mark&&selected===origin&&list===picks
  const name=mark?markName(mark):rests?t('Pausenwert','Rest duration'):t('Tonhöhe','Pitch')
  chooseSimilar({index,mark,current,point,range,picks,rests,name,pitchLabel,values:$('markValue').options,errorText,
    navigate:sign=>{
      if(!valid())return
      if(item)return showMark(sign)
      pages.focus({preventScroll:true})
      focus(sign.event,sign.head??0)
    },
    check:async change=>{
      if(!valid())throw new Error(t('Wähle die Stelle erneut.','Select the position again.'))
      const candidate=await busy(t('Prüfe Auswahl …','Checking selection…'),()=>api.previewEdit({
        file:current.file,hash:current.hash,change:asDisplayed(current,change)}))
      if(valid())return candidate
    },
    apply:change=>enqueue(()=>{
      if(!valid()){flag(t('Die Partitur hat sich geändert.','The score changed.'));return}
      pages.focus({preventScroll:true})
      return commit(change,null,0)
    })
  })
}

function actOnPhrase(operation,modifier=false){
  const notes=phrase(),first=notes[0]||selected,last=notes.at(-1)||selected
  if(!first)return
  const request={action:'range',operation,end:address(last)}
  if(operation==='copy'||operation==='cut'){
    const cut=operation==='cut'
    clipboard={...address(first),end:address(last),cut}
    toast(cut?t('Ziel wählen und einsetzen. Erst dann wird die Auswahl verschoben.','Select a destination and paste to complete the move.'):
      t('Kopiert. Ziel wählen und einsetzen.','Copied. Choose a destination and paste.'))
    draw()
    return
  }
  if(operation==='raise'||operation==='lower'){
    request.operation='transpose'
    request.semitones=(operation==='raise'?1:-1)*(modifier?12:1)
  }
  return commit(request,first,0)
}
export function playbackChords(){
  return isValid?harmonyTrack(index?.ordered,harmonyStaff,writtenInterval(doc.written)?.semitones||0):[]
}
function harmonies(){
  if(selected?.drums)return
  if(!selected||block||anchor||fingers||mark&&mark.role!=='harmony')return
  const revision=epoch
  let expected=doc
  input=add=advance=false
  const lookup=id=>{
    const point=index?.byID.get(id)
    if(revision!==epoch||!active()||!isValid||!point||expected!==doc)
      throw new Error(t('Partitur wurde geändert. Öffne das Symbol erneut.','Score changed. Reopen this symbol.'))
    return point
  }
  function show(id){
    const point=lookup(id)
    const item=index.marks[point.page].find(m=>m.event===point&&m.role==='harmony'&&m.editable)
    focus(point,point===selected?head:0,false,item)
    const element=pages.querySelector(item?'.markBox':'.noteRing')
    element?.scrollIntoView({block:'nearest',inline:'nearest'})
    return element?.getBoundingClientRect()
  }
  const staff={stream:selected.stream,voice:selected.voice||1}
  harmonyDialog(selected,doc.summary,{
    show,errorText,listen:listenToChord,shift:writtenInterval(doc.written)?.semitones||0,
    canDivide:!doc.written&&!/\\(?:lyricmode|repeat)\b/.test(doc.source),
    backing:{
      active:harmonyStaff?.stream===staff.stream&&harmonyStaff.voice===staff.voice,
      choose:enabled=>{harmonyStaff=enabled?staff:null}
    },
    async save(id,value,offset){
      const event=lookup(id)
      if(offset){
        await commit({action:'harmony',value,offset,split:true},event,0)
        expected=doc
        return lookup(selected.id).id
      }
      const markIndex=event.postMarks.findIndex(m=>m?.kind==='harmony')
      if(value===(event.postMarks[markIndex]?.value||''))return
      const request={action:'harmony',value}
      if(markIndex!==-1)request.markIndex=markIndex
      await commit(request,event,0)
      expected=doc
      lookup(id)
    }
  })
}

function inscription(){
  if(selected?.drums)return
  const item=mark,event=selected
  if(anchor||fingers||!event||(item&&(!item.editable||item.role!=='text')))return
  editStaffText(event,item,change=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{if(selected===event&&item===mark)return commit(change,event,head)})
  })
}
async function applySignature(change,event,h){
  if(change.action!=='meterChange')return commit(change,event,h)
  const scope=meterScope(index.ordered,event)
  if(scope.blocked(change))return flag(rebarLimit())
  if(!scope.preview(change))return commit(change,event,h)
  const current=doc,item=mark,original={...address(event),head:h}
  const request={...original,...change,rebar:true}
  const candidate=await busy(t('Setze Takte neu …','Rebarring…'),()=>api.previewEdit({
    file:current.file,hash:current.hash,change:request
  }))
  const valid=()=>doc===current&&isValid&&active()&&event===selected&&item===mark
  if(!candidate||!valid()||$('modal').open)return
  showRebarPreview({current:current.full??current,candidate,back:()=>{
    if(valid())changeHere(change)
  },apply:()=>enqueue(async()=>{
    if(!valid())return
    pages.focus({preventScroll:true})
    await commit(request,event,h)
  })})
}
function changeHere(preferred){
  const item=mark,event=selected
  if(!event||fingers||anchor||(item&&!item.signature))return
  if(item?.role==='barline'||item?.role==='repeat')return openForm(item.role,event)
  const scope=meterScope(index.ordered,event)
  changeDialog(event,preferred?.action||item?.role,change=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{
      if(event!==selected||item!==mark){
        flag(t('Die Partitur hat sich geändert. Wähle die Stelle erneut.','The score changed. Select the location again.'))
        return
      }
      if(item&&item.role!==change.action)mark=null
      return applySignature(change,event,head)
    })
  },scope,preferred)
}
function symbols(id){
  if(mark&&mark.role!=='beam')return
  const snapshot=index,range=mark?phraseBetween(mark.event,mark.last):phrase()
  const events=range.length?range:[selected]
  const change=(operation,value)=>{
    if(selected?.drums){
      if(selected.drums.length&&operation==='articulation')return commit({action:'drum',operation:'toggleArticulation',value})
      return
    }
    if(operation==='alternating'&&events.length<=2)
      return commit({action:operation,value,...(range.length&&{end:address(events.at(-1))})},events[0],range.length?0:head)
    if(['arpeggio','tremolo','breath','laissezVibrer','glissando'].includes(operation)){
      if(events.length===1)return commit({action:operation,value},events[0],head)
      return
    }
    return commit({action:'range',operation,value,end:address(events.at(-1))},events[0],range.length?0:head)
  }
  if(id==='staccato')return change('articulation','-.')
  const apply=(operation,value)=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{
      if(index!==snapshot)return
      return change(operation,value)
    })
  }
  if(id==='markings'||id==='phraseMarkings')chooseMarking(events,(value,action='articulation')=>apply(action,value),!!selected?.drums)
  else if(id==='phraseLines')chooseLines(events,apply)
  else chooseBeams(events,apply)
}
// Bind MIDI steps to the same serial edit queue and project revision as
// letter input. Rest-only entry keeps a stray note from replacing music.
let pendingSteps=0
const midi=midiInput({
  ready:()=>active()&&!$('pianoDock').hidden&&(isValid||!!writing),
  light:(key,velocity)=>($('drumPads').hidden?heldKey:heldDrum)(key,velocity),
  audition:(key,velocity)=>previewTone?.(key,velocity,!$('drumPads').hidden),
  write:(group,valid)=>{
    if(!input||rhythmOnly()||mark||anchor||block||fingers)return
    if(pendingSteps>=16){
      toast(t('Warteschlange voll. Diesen Anschlag bitte wiederholen.','Queue full. Please repeat this step.'))
      return
    }
    pendingSteps++
    // Reserve the step at the first key press. A duration or rest
    // typed during chord collection must follow the completed chord.
    const start=epoch
    enqueue(async()=>{
      const keys=await group
      if(!keys||epoch!==start||!input||rhythmOnly()||!valid())return
      if(selected?.drums){
        const values=keys.map(key=>drumKit.find(d=>d.midi===key)?.value)
        if(values.some(value=>!value))return flag(t('Spiele Schlagzeugtasten zwischen MIDI 35 und 81.','Play drum keys between MIDI 35 and 81.'))
        return playDrums(values,false,false,true)
      }
      if(keys.some(key=>key<12)){flag(t('Töne unter C0 können nicht gesetzt werden.','Cannot write pitches below C0.'));return}
      if(repitching()||add){
        if(keys.length!==1){flag(t('Spiele einen einzelnen Ton.','Play one note at a time.'));return}
        if(add&&currentPitch())return commit({action:'add',pitch:midiPitch(keys[0],selected.key)},selected,head,false,true)
        if(repitching()){
          const point=attack()
          if(!point){flag(messageForEnd());return}
          return commit({action:'pitch',pitch:midiPitch(keys[0],point.event.key)},point.event,point.head,false,true)
        }
      }
      const event=target()
      if(!event){flag(messageForEnd());return}
      const pitches=keys.map(key=>midiPitch(key,event.key))
      return commit({action:'input',pitches,duration},event,0,false,true)
    })
    chain=chain.finally(()=>{pendingSteps--})
  }
})
function describeKeyboard(drums){
  function label(button,tip,text){
    button.title=drums?tip:t(...button.dataset.tip.split('|'))
    button.setAttribute('aria-label',button.title)
    if(text)button.querySelector('.caption').textContent=drums?text:t(...button.dataset.l.split('|'))
  }
  label(tool('piano'),t('Schlagzeug ein- oder ausblenden · K','Show or hide drum pads · K'),t('Schlagzeug','Drums'))
  label($('pianoClose'),t('Schlagzeug ausblenden · K','Hide drum pads · K'))
  label(tool('down'),t('Voriges Instrument · ↓','Previous instrument · ↓'))
  label(tool('up'),t('Nächstes Instrument · ↑','Next instrument · ↑'))
  label(tool('chord'),t('Gleichzeitig anschlagen · ⇧ A–H','Play together · ⇧ A–H'),t('+ Schlag','+ Hit'))
}
function playDrums(values,shift=false,replace=false,quiet=false){
  if(!selected?.drums||block||anchor||mark||fingers)return
  const [value]=values
  if(value&&(shift||add)&&selected.drums.length){
    if(values.length!==1)return flag(t('Wähle ein weiteres Instrument.','Choose one more instrument.'))
    return commit({action:'drum',operation:'add',value},selected,head,false,quiet)
  }
  if(input){
    const event=target()
    if(!event?.drums)return flag(messageForEnd())
    const offset=entryPoint(event)?.offset
    return commit({action:'drum',operation:'input',drums:values,duration,...(offset&&{offset})},event,0,false,quiet)
  }
  if(replace&&selected.drums.length)return commit({action:'drum',operation:'replace',value})
  if(value&&!quiet)previewTone?.(drumInfo(value).midi,70,true)
}
function changeDrum(direction){
  const at=drumKit.findIndex(d=>d.value===selected.drums[head])
  for(let i=at+direction;drumKit[i];i+=direction){
    const {value}=drumKit[i]
    if(!selected.drums.includes(value))return commit({action:'drum',operation:'replace',value})
  }
}
function pianoToggle(){
  if(selected?.drums)pads=!pads
  else{
    piano=!piano
    localStorage.piano=piano?'on':'off'
  }
  if(!keyboardOpen())midi.stop()
  pages.focus({preventScroll:true})
  draw(true)
}
initDrums({onPad:(value,shift,replace)=>enqueue(()=>playDrums([value],shift,replace))})
initPiano({
  onToggle:pianoToggle,
  onInput:()=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{
      if(picks.length)focus(selected,head)
      return command(input?'select':'input')
    })
  },
  onKey:(midi,shift)=>enqueue(()=>{
    const chord=(shift||add)&&!!currentPitch()
    if(mark?.role==='grace')return updateGrace({pitch:pianoPitch(midi,mark.event.key)})
    if(picks.length||rhythmOnly()||fingers||block||(!input&&!chord)||mark||anchor){previewTone?.(midi);return}
    const e=chord?selected:target()
    if(!e){flag(messageForEnd());return}
    if(repitching())return repitch(pianoPitch(midi,target()?.key))
    return commit({action:chord?'add':'input',pitch:pianoPitch(midi,e.key),duration},e,e===selected?head:0)
  })
})
function openForm(role,point){
  const snapshot=doc,range=phrase()
  const event=role==='repeat'&&range.length?range[0]:point
  if(!(role==='pickup'?index?.pickup:event?.[role]))return
  const h=event===selected?head:0
  const apply=change=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{
      if(snapshot!==doc||!isValid)return
      return commit(change,event,h)
    })
  }
  if(role==='pickup')return pickupDialog(index.pickup,apply,noteIcon)
  if(role==='barline')return barlineDialog(event,apply,()=>openForm('repeat',event))
  repeatDialog(event,doc.summary.barLabels,range.at(-1)?.bar,apply)
}
function selectBlock(base,edge=base,scroll=true){
  if(!grid||!isValid||writing)return
  const next=grid.select(base,edge)
  if(!next?.events.length){
    flag(t('Für diese Notenzeilen fehlt eine eindeutige Stelle im Notenbild. Öffne score.ly.',
      'No editable position is available on these staves. Open score.ly.'))
    return
  }
  block=next
  picks=[]
  staffAim=null
  mark=anchor=null
  fingers=chainScope=advance=input=add=extend=false
  selected=block.events[0]
  head=startAt=0
  flag()
  clearHover()
  pages.focus({preventScroll:true})
  draw(scroll)
  onSelect?.(selected.box.n,[])
}
function stepBlock(key,extendSelection){
  if(!grid||!selected)return
  const here=block?.edge??grid.corner(selected)
  const dx=key==='arrowright'?1:key==='arrowleft'?-1:0
  const dy=key==='arrowdown'?1:key==='arrowup'?-1:0
  if(!block&&dx)return selectBlock(here)
  const edge={k:here.k+dx,row:here.row+dy}
  if(!grid.rows[edge.row]||grid.labels[edge.k]==null)return
  selectBlock(extendSelection?block?.base??here:edge,edge)
}
function previewBars(request,description,back,dialogActive){
  const current=doc,origin=selected,range=block
  const valid=()=>doc===current&&isValid&&active()&&selected===origin&&block===range
  const render=change=>api.previewEdit({file:current.file,hash:current.hash,change:asDisplayed(current,change)})
  return busy(t('Prüfe Notensatz …','Checking score…'),async()=>{
    let candidate,change=request
    try{candidate=await render(change)}
    catch(e){
      const replaceable=change.action==='staffMarks'&&e.message==='The selection already starts with a different dynamic.'||
        ['place','move'].includes(change.operation)&&e.message==='The destination contains music or markings.'
      if(!replaceable||!valid())throw e
      change={...request,replace:true}
      candidate=await render(change)
    }
    if(!valid()||(dialogActive?!dialogActive():$('modal').open))return
    const structural=['bars','splitBar','joinBars'].includes(change.action)
    const show=structural?showBarPreview:showPassagePreview
    show({current:current.full??current,candidate,change,description,back:()=>{
      if(!valid())return
      if(back)back()
      else pages.focus({preventScroll:true})
    },apply:()=>enqueue(async()=>{
      if(!valid()){flag(t('Partitur wurde geändert.','Score changed.'));return}
      pages.focus({preventScroll:true})
      const before=epoch
      await commit(change,null,0,true)
      // A mapped paste selects the transferred voice. A whole-bar selection
      // here would make the next edit affect untouched voices as well.
      if(!grid||before!==epoch||change.voices)return
      if(change.to){
        const row=grid.rows.findIndex(r=>r.streams.includes(change.to.streams[0]))
        const last=grid.rows.findIndex(r=>r.streams.includes(change.to.streams.at(-1)))
        selectBlock({k:grid.labels.indexOf(change.to.bar),row},{k:grid.labels.indexOf(candidate.summary.destinationEnd),row:last})
      }else if(['explode','implode'].includes(change.operation)){
        const row=grid.rows.findIndex(r=>r.streams.includes(change.streams[0]))
        const last=grid.rows.findIndex(r=>r.streams.includes(change.streams.at(-1)))
        selectBlock({k:grid.labels.indexOf(change.bar),row},{k:grid.labels.indexOf(change.endBar),row:last},false)
      }else if(change.action==='bars'&&change.operation!=='remove'){
        const {start,count}=candidate.summary
        selectBlock({k:start,row:0},{k:start+count-1,row:grid.rows.length-1},false)
      }else if(!structural&&range)selectBlock(range.base,range.edge,false)
    })})
  })
}

function pasteBlock(action='paste'){
  const repeat=action==='barRepeat',exchange=action==='exchange'
  const source=repeat?block:clipboard
  if(!grid||!selected||!source?.streams)return
  $('toast').hidden=true
  const target=grid.corner(selected)
  const k=repeat?source.end+1:block?.start??target.k
  const row=repeat?source.top:block?.top??target.row
  const to=grid.destination(source,k,row)
  if(!to){
    flag(t('Für die Auswahl fehlen am Ziel Takte oder Notenzeilen.','The selection needs more bars or staves at the destination.'))
    return
  }
  const {bar,endBar,streams,cut}=source
  const stop=k+source.end-source.start
  const destination={...to,endBar:grid.labels[stop],start:k,end:stop,top:row,bottom:row+source.bottom-source.top}
  if(action==='barVoiceMap'){
    const snapshot=grid,origin=selected
    return voiceMapDialog({grid,source,destination,operation:cut?'move':'place',errorText,
      review:(operation,voices,back,active)=>{
        if(grid!==snapshot||clipboard!==source||origin!==selected||!active())
          throw new Error(t('Kopiere den Taktbereich erneut.','Copy the bars again.'))
        const label=operation==='place'?t('Einsetzen','Paste'):operation==='move'?t('Verschieben','Move'):t('Tauschen','Exchange')
        const arrow=operation==='exchange'?' ↔ ':' → '
        const names=rangeLabel(grid,source)+arrow+rangeLabel(grid,destination)
        const routes=voices?.map(pair=>pair.from+arrow+pair.to).join(', ')
        const detail=routes?t('Stimmen ','Voices ')+routes:t('Alle Stimmen','All voices')
        return previewBars({action:'staffRange',operation,bar,endBar,streams,to,...(voices&&{voices})},
          [label,names,detail].join(' · '),back,active)
      }})
  }
  if(exchange){
    return previewBars({action:'staffRange',operation:'exchange',bar,endBar,streams,to},
      rangeLabel(grid,source)+' ↔ '+rangeLabel(grid,destination))
  }
  const label=cut?t('Verschieben','Move'):repeat?t('Wiederholen','Repeat'):t('Einsetzen','Paste')
  return previewBars({action:'staffRange',operation:cut?'move':'place',bar,endBar,streams,to},
    label+' · '+barName(source)+' → '+t('Takt ','Bar ')+to.bar)
}

function blockAction(id,modifier=false,value){
  if(!grid||!selected)return
  const point=selected,snapshot=grid
  const range=block??grid.select(grid.corner(anchor||point),grid.corner(point))
  if(!range)return
  const {bar,endBar,streams,start,end,top,bottom}=range
  const full=grid.complete&&top===0&&bottom===grid.rows.length-1
  const preview=(request,name,back)=>enqueue(()=>{
    if(snapshot===grid&&selected===point)return previewBars(request,name,back)
  })
  if(id==='chooseBars')return selectBars(grid,range,(base,edge)=>{
    if(snapshot===grid)selectBlock(base,edge)
  })
  if(id==='barArrange'){
    if(grid.rows.length<2){
      flag(t('Zum Verteilen oder Zusammenführen brauchst du mindestens zwei Notenzeilen.',
        'Open a score with at least two staves to distribute or combine chords.'))
      return
    }
    const original=block
    return arrangeStavesDialog({grid,range,errorText,review:(operation,choice,back,active)=>{
      if(grid!==snapshot||block!==original||selected!==point||!active())
        throw new Error(t('Wähle den Taktbereich erneut.','Select the bars again.'))
      const {streams,bar,endBar}=choice
      const title=operation==='explode'?t('Akkorde verteilen','Distribute chords'):t('Zu Akkorden verbinden','Combine into chords')
      return previewBars({action:'staffRange',operation,streams,bar,endBar},
        title+' · '+rangeLabel(grid,choice),back,active)
    }})
  }
  if(id==='barTranspose'){
    if(doc.partId){flag(t('Öffne die Partitur, um mit Tonart zu transponieren.','Open the full score to transpose key signatures.'));return}
    if(!full){flag(t('Wähle zuerst alle Notenzeilen aus.','Select all staves first.'));return}
    const current=doc
    return transposeBarsDialog({range,label:barName(range),errorText,partial:start>0||end+1<grid.labels.length,
      preview:(...args)=>{
        if(snapshot!==grid||block!==range||point!==selected||current!==doc||!isValid||!active())
          throw new Error(t('Wähle die Takte erneut aus.','Select the measures again.'))
        return previewBars(...args)
      }})
  }
  if(id==='barFilter'){
    if(tool(id).disabled)return
    return filterNotes(index,grid,range,list=>{
      if(snapshot!==grid||block!==range||!isValid||!active())return
      pages.focus({preventScroll:true})
      focus(list[0].event,list[0].head,false,null,list.length>1?list:[])
      pickHighlights[0]?.scrollIntoView({block:'nearest',inline:'nearest'})
    })
  }
  if(id==='allRows')return selectBlock({k:start,row:0},{k:end,row:grid.rows.length-1},false)
  if(!grid.complete&&['insertBars','splitBar'].includes(id)){
    flag(t('Für diese Besetzung bearbeite die Taktgrenzen in score.ly.','Edit measure boundaries for this ensemble in score.ly.'))
    return
  }
  if(id==='insertBars')return insertBars(range,preview)
  if(id==='splitBar')return previewBars({action:'splitBar',...address(point)},t('Teilen · ','Split · ')+positionLabel(point,doc.summary))
  if(id==='joinBars'||id==='removeBars'||id==='duplicateBars'){
    if(!full){flag(t('Wähle zuerst alle Notenzeilen aus.','Select all staves first.'));return}
    const label=id==='joinBars'?t('Verbinden','Join'):id==='removeBars'?t('Entfernen','Remove'):t('Duplizieren','Duplicate')
    const request=id==='joinBars'?{action:'joinBars',stream:streams[0],bar,index:0,endBar}:
      {action:'bars',operation:id==='removeBars'?'remove':'duplicate',stream:streams[0],bar,endBar}
    return previewBars(request,label+' · '+barName(range))
  }
  if(id==='barCopy'||id==='barCut'){
    const cut=id==='barCut'
    clipboard={bar,endBar,streams,start,end,top,bottom,cut}
    toast(rangeLabel(grid,range)+(cut?t(' · Zum Verschieben Ziel wählen und einsetzen.',' · Choose where to paste to complete the move.'):
      t(' · Kopiert.',' · Copied.')))
    draw()
    return
  }
  if(id==='barRepeat')return pasteBlock(id)
  if(id==='barClear')return previewBars({action:'staffRange',operation:'clear',bar,endBar,streams},t('Leeren · ','Clear · ')+rangeLabel(grid,range))
  if(id==='barRaise'||id==='barLower'){
    const targets=barPitches(range)
    if(!targets.length||range.partial){
      flag(t('Wähle einen Bereich mit vollständig bearbeitbaren Tonhöhen.','Select a range with editable pitches throughout.'))
      return
    }
    const semitones=(id==='barRaise'?1:-1)*(modifier?12:1)
    return previewBars({action:'batchPitches',targets,semitones,includeGrace:true},rangeLabel(grid,range)+' · '+
      (semitones>0?'+':'')+semitones+t(' HT',' st'))
  }
  const change={action:'staffMarks',bar,endBar,streams}
  if(id==='barDynamic')return previewBars({...change,operation:'dynamic',value},value+' · '+rangeLabel(grid,range))
  if(id==='barMarkings'||id==='staccato'){
    if(!range.events.some(e=>e.pitches.length))return
    const toggle=marking=>preview({...change,operation:'articulation',value:marking},
      articulationName(marking)+' · '+rangeLabel(snapshot,range))
    if(id==='staccato')return toggle('-.')
    return chooseMarking(range.events,toggle,true)
  }
  if(id==='exitBars')focus(point)
}

async function openEnsemble(stream=selected?.stream){
  const current=doc,origin=selected
  if(!current||!isValid||writing)return
  const {file,hash}=current
  const valid=()=>doc===current&&isValid&&!writing
  const ensure=()=>{
    if(valid())return true
    toast(t('Partitur wurde geändert.','Score changed.'))
    return false
  }
  midi.reset()
  let parts
  try{parts=await busy(t('Lese Besetzung …','Reading instruments…'),()=>api.ensemble({file,hash}))}
  catch(e){toast(errorText(e));return}
  if(!parts||!ensure()||$('modal').open)return
  function edit(initial,error){
    if(ensure())chooseEnsemble({parts,stream,catalog:instrumentCatalog,initial,error,preview})
  }
  async function preview(draft){
    if(!ensure())return
    const change=origin?{...address(origin),head,...draft}:draft
    let candidate
    try{
      candidate=await busy(t('Setze Partitur …','Engraving score…'),()=>api.previewEdit({file,hash,change}))
    }catch(e){if(!$('modal').open)edit(draft,errorText(e));return}
    if(!candidate||!ensure()||$('modal').open)return
    showEnsemblePreview({current:current.full??current,candidate,back:()=>edit(draft),apply:()=>{
      if(!ensure())return
      if(!active())toggle()
      enqueue(async()=>{
        if(!ensure())return
        pages.focus({preventScroll:true})
        command('select')
        await commit(change,null,0)
      })
    }})
  }
  edit()
}

function structural(id){
  const snapshot=doc
  if(id==='settings')return openSettings({file:doc.file,hash:doc.hash})
  if(id==='bars'&&selected){
    const point=selected
    barActions(point,doc.summary.barLabels.filter(b=>b!=='0').length,index.pickup,action=>{
      if(doc!==snapshot||!isValid){toast(t('Partitur wurde geändert.','Score changed.'));return}
      enqueue(()=>commit({action},point,0))
    },role=>{if(doc===snapshot&&isValid)openForm(role,point)},id=>enqueue(()=>{
      if(doc===snapshot&&point===selected)return blockAction(id)
    }))
  }
}
function divide(actual=3,other=false){
  if(selected?.drums)return
  if(anchor&&anchor.bar===selected.bar)return transform('regroup',false,other?undefined:actual)
  if(fingers||anchor||mark)return
  const event=target()
  if(!event){flag(messageForEnd());return}
  if(event.tuplet){
    const group=index.marks[event.page].find(m=>m.role==='tuplet'&&m.event.stream===event.stream&&
      m.event.bar===event.bar&&m.event.tuplet?.start===event.tuplet.start)
    if(group)focus(group.event,0,false,group)
    else flag(t('Bearbeite diese Gruppe in score.ly.','Edit this group in score.ly.'))
    return
  }
  const value=input?duration:event.duration
  if(!other)return commit(divisionChange(value,actual),event,0)
  const snapshot=index
  chooseDivision(value,change=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{if(index===snapshot)return commit(change,event,0)})
  })
}
function switchVoice(value){
  if(selected?.drums)return
  if(!selected||fingers||mark||block)return
  if(value==='transfer'){draw();return transform('voices')}
  const count=selected.voiceCount||1
  const n=Number(value)
  if(value==='partialVoice'||anchor&&n===count+1){
    const range=anchor?phrase():[selected]
    if(!range.length||range[0].bar!==range.at(-1).bar){
      flag(t('Begrenze die neue Stimme auf einen Takt.','Keep the new voice within a single bar.'))
      return
    }
    return commit({action:'addVoice',end:address(range.at(-1))},range[0],0)
  }
  if(anchor)return
  if(value==='addVoice'||n===count+1)return commit({action:'addVoice'},selected,0)
  if(value==='removeVoice')return commit({action:'removeVoice',voice:count},selected,0)
  const note=voiceAt(index,selected,n)
  if(note)focus(note)
  else flag(t('Lege zuerst Stimme '+(count+1)+' an.','Create voice '+(count+1)+' first.'))
}
$('voice').onchange=e=>{
  const value=e.target.value
  pages.focus({preventScroll:true})
  enqueue(()=>switchVoice(value))
}
function openTies(){
  if(!currentPitch()||anchor||fingers||(mark&&mark.role!=='tie'))return
  const snapshot=index,origin=selected
  const labels=[...$('noteValues').children].map(b=>b.title.split(' · ')[0])
  tieDialog({event:selected,head,values,labels,noteIcon,pitchLabel,apply:(change,event,h)=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{if(index===snapshot&&selected===origin)return commit(change,event,h)})
  }})
}
function positions(){
  return isValid&&active()&&doc?trail.positions(doc.hash,index,doc.written):[]
}
function visitEdit({event,head:h,mark:item}){
  if(!active()||!isValid||writing||index?.byID.get(event.id)!==event)return
  input=fingers=false
  if(item)return showMark(item)
  pages.focus({preventScroll:true})
  focus(event,h)
}
export function recentEdits(){
  return positions().map(point=>{
    const {event,head:h,id,mark:item}=point
    const drum=drumInfo(event.drums?.[h])
    let name=drum?t(drum.de,drum.en):event.pitches[h]?pitchLabel(event.pitches[h]):t('Pause','Rest')
    if(item){
      const detail=item.signature?signatureValue(item):item.role==='articulation'?articulationName(item.value):
        ['dynamic','fingering','harmony','text'].includes(item.role)?item.value:''
      name=[markName(item),detail].filter(Boolean).join(' · ')
    }
    return {bar:event.bar,id,name,label:positionLabel(item||event,doc.summary),open:()=>visitEdit(point)}
  })
}
function jumpEdit(direction=0){
  const list=positions()
  if(!list.length){
    flag(t('Noch keine bearbeitete Stelle in dieser Fassung.','No edits in this revision yet.'))
    return
  }
  const i=list.findIndex(p=>p.event===selected&&(mark?p.mark?.segments===mark.segments:!p.mark&&p.head===head))
  const dest=list[direction&&i>=0?i+direction:0]
  if(dest)visitEdit(dest)
  else flag(direction>0?t('Älteste Bearbeitung erreicht.','Reached the oldest edit.'):t('Neueste Bearbeitung erreicht.','Reached the newest edit.'))
}

function stepStaff(direction){
  if(!grid||!selected||block||fingers)return
  const from=target()||selected
  const here=staffAim?.event===from?staffAim:null
  const voice=here?.voice||from.voice||1
  const onset=here?.onset??(from.onset+(entryPoint(from)?.offset||0))
  const step=staffStep(grid,index,from,direction,onset,voice)
  if(!step){
    flag(t('Keine bearbeitbare Position in der Nachbarzeile.','No editable position on the adjacent staff.'))
    return
  }
  const exact=Math.abs(step.event.onset-onset)<1e-8
  if(input&&!exact&&!step.offset){
    flag(t('Hier klingt bereits eine Note oder der Einsatz liegt zwischen zwei Werten. Wechsle zur Auswahl mit Esc.',
      'A note is sounding here or the beat falls between subdivisions. Press Esc to navigate in select mode.'))
    return
  }
  if(input&&step.offset&&!restGrid(step.event,duration,step.offset,inserting()).some(p=>p.offset===step.offset)){
    flag(t('Dieser Einsatz lässt sich hier nicht genau setzen.','This onset cannot be placed exactly here.'))
    return
  }
  focus(step.event)
  staffAim={...step,voice}
  if(input&&step.offset){
    restTarget=step.event
    startAt=step.offset
    draw(true)
  }
  if(!input&&!exact&&!step.offset)toast(t('Der gewählte Ton oder die Pause beginnt vor dieser Zählzeit.','The selected note or rest starts before this beat.'))
}

function startEntry(mode){
  if(selected?.drums&&mode!=='input')return flag(t('Nutze N für die Schlagzeugeingabe.','Use N for drum input.'))
  midi.reset()
  const keep=input&&!block&&!mark&&!anchor&&!add
  const aim=staffAim?.event===selected?staffAim:null
  if(!keep&&aim&&Math.abs(aim.onset-selected.onset)>1e-8&&
      (!aim.offset||!restGrid(selected,duration,aim.offset,mode==='insertInput').some(p=>p.offset===aim.offset))){
    flag(t('Wähle für die Eingabe einen genauen Noten- oder Pausenanfang.','Select a note or rest onset for input.'))
    return
  }
  if(!keep)advance=false
  input=true
  entryMode=mode
  rhythmRest=false
  rhythmDots=''
  fingers=add=extend=chainScope=false
  mark=anchor=block=null
  if(target()?.tuplet)duration=target().duration
  if(!keep&&aim?.offset){restTarget=selected;startAt=aim.offset}
  clearHover()
  draw(true)
}

function entryDialog(){
  const snapshot=index
  chooseEntry(input&&entryMode,id=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{if(index===snapshot)return command(id)})
  })
}

function selectChordTone(step){
  if(!selected?.chord||mark||anchor||fingers)return
  const keys=selected.drums?drumKeys(selected):selected.pitches.map(p=>unpack(p).midi)
  const order=keys.map((midi,h)=>({h,midi})).sort((a,b)=>a.midi-b.midi)
  const next=order[order.findIndex(p=>p.h===head)+step]
  if(!next)return
  head=next.h
  flag()
  draw(true)
  onSelect?.(selected.box.n,[next.midi],!!selected.drums)
}
function restVisibility(direct=false){
  if(!grid)return
  const point=anchor||block||mark||fingers?null:selected
  const snapshot=index,hidden=grid.hiddenRests
  const apply=(rest,visible)=>commit({action:'restVisibility',visible,voice:rest.voice||1},rest,0)
  if(direct&&point?.drums)return
  if(direct&&point?.freeRest){
    if(printedRest(point))return apply(point,false)
    flag(t('Diese Pause lässt sich hier nicht ausblenden.','This rest cannot be hidden here.'))
    return
  }
  restList({hidden,point,summary:doc.summary,errorText,review:(rests,back,active)=>{
    if(index!==snapshot)throw new Error(t('Partitur wurde geändert.','Score changed.'))
    const targets=rests.map(rest=>({...address(rest),voice:rest.voice||1}))
    return previewBars({action:'batchRestVisibility',visible:true,targets},
      targets.length+t(targets.length===1?' Pause einblenden':' Pausen einblenden',
        targets.length===1?' rest to show':' rests to show'),back,active)
  },apply:(rest,visible)=>{
    pages.focus({preventScroll:true})
    enqueue(()=>{if(index===snapshot)return apply(rest,visible)})
  }})
}
function command(id,modifier=false,shift=false){
  flag()
  if(id==='restVisibility')return restVisibility()
  if(id==='inputOptions')return entryDialog()
  if(['insertInput','rhythmInput','repitchInput'].includes(id))return startEntry(id)
  if(id==='piano')return pianoToggle()
  if(id==='ensemble')return openEnsemble()
  if(clipboard?.streams&&['paste','barPaste','barVoiceMap','exchange'].includes(id))
    return pasteBlock(shift&&id!=='exchange'?'barVoiceMap':id)
  if(id==='exchange'&&!block)return transform(id)
  if(id==='bars'&&block)return blockAction('chooseBars')
  if(block&&!['input','select','settings','bars','append'].includes(id))return blockAction(id,modifier)
  if(id==='tuplet'||id==='division')return divide(3,id==='division')
  if(id==='bars'||id==='settings')return structural(id)
  if(id==='phraseRepeat')return openForm('repeat',selected)
  if(id==='regroup')return transform('regroup')
  if(id==='copyDynamics')return transform('dynamics')
  if(id==='similar'||id==='filterPitches')return similarDialog()
  if(id==='tieOptions'||id==='editTie')return openTies()
  if(id==='noteObjects'||id==='markObjects')return offerSelection()
  if(id==='likePrev'||id==='likeNext')return browseMark(id==='likePrev'?-1:1)
  if(id==='tieScope'){chainScope=!chainScope;draw();return}
  if(id==='changes'||id==='changeSignature')return changeHere()
  if(id==='graces'||id==='changeGraces')return graceDialog()
  if(id==='lyrics'||id==='changeLyrics')return lyricDialog()
  if(id==='select'||id==='input'||id==='fingers'||id==='fingerExit'){
    if(id==='fingers'&&!currentPitch()){flag(t('Wähle zuerst eine Note.','Select a note first.'));return}
    midi.reset()
    fingers=id==='fingers'&&!fingers
    if(fingers)descending=selected.chord&&fingerOrder(selected,false).at(-1)===head
    fingerScope=mark?.role==='fingering'&&mark.headIndex!=null?'perHead':undefined
    if(id==='input')return startEntry(id)
    input=false
    mark=anchor=block=null
    advance=add=extend=chainScope=false
    clearHover()
    draw()
    return
  }
  if(id==='append'){fingers=false;return commit({action:'append',stream:selected?.stream},null)}
  if(!selected)return
  if(fingers){
    if(id==='fingerOrder'){descending=!descending;draw();return}
    if(id==='perHead'||id==='perChord'){fingerScope=id;draw();return}
    if(id==='delete'||id==='fingerClear')return setFinger('')
    const side=({fingerPrev:'prev',fingerNext:'next',prev:'prev',next:'next'})[id]
    const step=side&&fingerStep(side)
    if(step)focus(step.event,step.head)
    return
  }
  if(id==='collapse'||id==='toNote'){focus(selected,head);return}
  if(mark?.role==='grace')return graceKey(id,modifier)
  if(id==='harmony'||id==='changeHarmony')return harmonies()
  if(id==='text'||id==='changeText')return inscription()
  if(['markings','phraseMarkings','phraseLines','beams','phraseBeams','beamGroup','staccato'].includes(id))return symbols(id)
  if(mark){
    if(['delete','flipMark','markPrev','markNext','reverse','eraseMark','untuplet','prev','next'].includes(id))
      return editMark(({delete:'eraseMark',prev:'markPrev',next:'markNext'})[id]||id,null,{edge:shift?'start':'end',shift})
    return
  }
  if(id==='prev'||id==='next'){if(selected[id])focus(selected[id],0,shift||extend);return}
  if(selected.drums&&!['dot','doubleDot','chord'].includes(id)){
    if(id==='rest'&&input)return playDrums([])
    if(!selected.drums.length)return
    if(id==='rest'||id==='delete')return commit({action:'drum',operation:id})
    if(id==='up'||id==='down')return changeDrum(id==='up'?1:-1)
    return
  }
  if(id==='transform'||id==='phraseTransform')return transform()
  if(id==='enharmonic'&&anchor)return transform('respell')
  if(id==='paste'||id==='repeatMusic')return transform(id,shift)
  if(id==='copy'||id==='cut')return actOnPhrase(id)
  if(anchor){
    if(id==='tie'||id==='commonTies'){
      const range=phrase()
      if(range.length>1)return commit({action:'commonTies',end:address(range.at(-1))},range[0],0)
      return
    }
    const op=({up:'raise',down:'lower',delete:'clear'})[id]||id
    if(['raise','lower','clear','slur','crescendo','decrescendo'].includes(op))return actOnPhrase(op,modifier)
    return
  }
  if(id==='crescendo'||id==='decrescendo')return startHairpin(id)
  if(id==='phrase'){
    input=advance=add=false
    extend=!extend
    draw()
    if(extend)toast(t('Klicke auf die letzte Note der Phrase.','Click the last note in the phrase.'))
    return
  }
  if(repitching()&&['rest','dot','doubleDot','chord','tie','headTie'].includes(id))return
  if(rhythmOnly()){
    if(id==='chord')return
    if(id==='rest'){rhythmRest=!rhythmRest;draw();return}
    if(id==='dot'||id==='doubleDot'){
      const dots=id==='dot'?'.':'..'
      rhythmDots=rhythmDots===dots?'':dots
      draw()
      return
    }
  }
  if(id==='chord'){add=!add;draw();return}
  if(id==='dot'||id==='doubleDot'){
    if(!input&&selected.durationTicks)return
    const d=input?duration:selected.duration
    const base=d.split('.')[0],dotted=base+(id==='dot'?'.':'..')
    return setDuration(d===dotted?base:dotted)
  }
  if(id==='rest'&&input){
    if(!target()){flag(messageForEnd());return}
    return commit({action:'input',pitch:'r',duration},target(),0)
  }
  if(id==='delete'||id==='rest')return commit({action:id})
  if(!currentPitch())return
  if(id==='headTie'&&selected.chord){
    const fill=selected.next?.freeRest&&!selected.tied&&!selected.headMarks.some(m=>m.tied)
    return commit({action:'headTie',duration:fill?(input?duration:selected.duration):undefined})
  }
  if(id==='tie'){
    const matches=commonHeads(selected).length
    if(!selected.tied&&matches&&(selected.headMarks.some(m=>m.tied)||
      matches!==selected.next.pitches.length||matches!==selected.pitches.length))
      return commit({action:'commonTies'})
    return commit({action:'tie',duration:input&&!selected.tied?duration:undefined})
  }
  if(id==='up'||id==='down')return commit({action:'transpose',semitones:(id==='up'?1:-1)*(modifier?12:1)})
  const alter={flat:'f',natural:'natural',sharp:'s',enharmonic:'enharmonic'}[id]
  if(alter)return commit({action:'accidental',value:alter})
  if(id==='alterations'){
    const event=selected,h=head
    chooseAccidental(pitchLabel(currentPitch()),unpack(currentPitch()).alter,event.headMarks[h].suffix,value=>{
      pages.focus({preventScroll:true})
      enqueue(()=>{if(selected===event&&head===h)return commit({action:'accidental',value})})
    })
  }
}
function help(){
  const nodes=[el('p','',t('Jeder gültige Schritt wird in score.ly gespeichert. Die grüne Markierung zeigt die Auswahl, der orange Strich die nächste Eingabestelle.',
    'Each valid step saves to score.ly. Green marks the selection. The orange line shows where the next note goes.'))]
  for(const [key,de,en] of [
    ['⌥ ⇧ R','Rhythmus mit 1–7 eingeben · 0 schaltet Pausen um','Write rhythm with 1–7 · 0 toggles rests'],
    ['⌥ ⇧ P','Nur Tonhöhe · Pausen und Bindungen überspringen','Pitch only · skip rests and ties'],
    [api.mac?'⌘ K':'Ctrl K','Akkordsymbol · Leertaste geht weiter','Chord symbol · Space to advance'],
    ['N / Esc','Eingabe starten oder beenden','Start or leave input'],
    ['⇧ N','Noten einschieben und Folgetöne weiterrücken','Insert notes and shift the following music'],
    [api.mac?'⌥ ⇧ ↑ ↓':'Alt ⇧ ↑ ↓','Zur gleichen Zählzeit in der Nachbarzeile','Same beat on the adjacent staff'],
    [api.mac?'⌘ ⇧ G':'Ctrl ⇧ G','Zur letzten Bearbeitung dieser Fassung','Last edit in this revision'],
    ['Alt ⇧ ← →','Ältere oder neuere Bearbeitungsstelle','Older or newer edit location'],
    [api.mac?'⌥ ← →':'Alt ← →','Einsatz innerhalb einer Pause wählen, auch mit Alt-Klick','Choose a start within a rest, or Alt-click'],
    ['⇧ I','Besetzung bearbeiten','Edit instruments'],
    [api.mac?'⌘ ⇧ P':'Ctrl ⇧ P','Einzelstimme oder Gesamtpartitur öffnen','Open a part or the full score'],
    ['K','Klaviatur oder Schlagzeug ein- und ausblenden','Show or hide piano or drum pads'],
    ['A–H','Schlagzeug mit N eingeben, mit ⇧ gleichzeitig anschlagen','Enter drums in N mode, hold ⇧ for simultaneous hits'],
    ['⇧ F10','Alle Zeichen an dieser Stelle, auch per Rechtsklick','Show all items here, also by right-click'],
    [api.mac?'⌘ F':'Ctrl F','Ähnliche Töne oder Zeichen finden und bearbeiten','Find and edit similar notes or markings'],
    ['V','Vorschläge an der Note bearbeiten','Edit grace notes before the note'],
    [api.mac?'⌘ G':'Ctrl G','Zu Takt oder Probenzeichen springen','Go to a bar or rehearsal mark'],
    [api.mac?'⌘ L':'Ctrl L','Liedtext zu einer Stimme schreiben','Write lyrics for a voice'],
    ['I, 0–5','Fingersätze fortlaufend eingeben','Enter fingerings in sequence'],
    ['⇧ + '+t('Leertaste','Space'),'Im Fingersatz zurück · ohne ⇧ weiter','Previous fingering · forward without ⇧'],
    ['V · ⇧ V','Freie Pause ausblenden · Liste zum Einblenden','Hide selected rest · list hidden rests'],
    ['X','Artikulation oder Fingersatz umkehren','Flip articulation or fingering'],
    [api.mac?'⌘ T':'Ctrl T','Text an der Note oder Pause','Staff text at a note or rest'],
    ['A–G','Ton setzen, B entspricht H','Enter a pitch'],
    ['⇧ A–G','Ton zum Akkord hinzufügen','Add a chord tone'],
    [api.mac?'⌥ ↑ ↓':'Alt ↑ ↓','Höheren oder tieferen Akkordton auswählen','Select a higher or lower chord tone'],
    [api.mac?'⌥ ← →':'Alt ← →','Spielzeichen auswählen, dann zum vorigen oder nächsten derselben Art springen','Select an attached marking, then jump to the previous or next of its kind'],
    ['Enter','Haltebögen und Gesamtdauer bearbeiten','Edit ties and total duration'],
    ['T','Gemeinsame Töne in der Phrase binden oder lösen','Tie or untie common tones in a selection'],
    ['4 / 5 / 6','Achtel, Viertel, Halbe','Eighth, quarter, half'],
    [api.mac?'⌘ 2–9':'Ctrl 2–9','Rhythmus teilen, z. B. 3 für Triole','Divide the beat, e.g. 3 for a triplet'],
    [api.mac?'⌥ 1–4':'Alt 1–4','Stimme wechseln oder hinzufügen · bei Auswahl nur für diese Schläge','Switch or add a voice · selected beats only for a passage'],
    ['. / Alt + .','Einfach oder doppelt punktieren','Single or double dot'],
    ['0','Pause','Rest'],
    ['← →','Vorige oder nächste Note','Previous or next note'],
    ['↑ ↓','Halbton, mit ⌘ oder Strg eine Oktave','Semitone, with Cmd or Ctrl an octave'],
    ['− / = / +','Be, Auflösung, Kreuz','Flat, natural, sharp'],
    ['J','Enharmonisch umdeuten','Respell enharmonically'],
    ['⇧ T','Nur den gewählten Akkordton binden','Tie only the selected chord tone'],
    ['T / ⇧ S','Haltebogen oder Staccato','Tie or staccato'],
    ['⇧ ← →','Phrase auswählen, auch per ⇧ + Klick','Select a phrase, or Shift-click'],
    [api.mac?'⌘ ⇧ →':'Ctrl ⇧ →','Takt wählen, auch per Klick ins freie System','Select measure, also by clicking empty staff space'],
    ['↖ ↘','Zwischen den Notenlinien ziehen und Takte auswählen','Drag from blank staff space to select bars'],
    ['⇧ + '+t('Leertaste','Space'),'Schleife über die gewählten Takte ein- oder ausschalten','Toggle loop for the selected bars'],
    ['⇧ ↑ ↓ ← →','Taktbereich über Zeilen und Takte erweitern','Extend measure selection across staves and bars'],
    ['A','Im Taktbereich Akkorde verteilen oder zusammenführen','Distribute or combine chords in selected bars'],
    [api.mac?'⌘ A':'Ctrl A','Alle Takte und Notenzeilen wählen','Select all bars and staves'],
    [api.mac?'⌫ / ⌘ ⌫':'Del / Ctrl Del','Taktinhalt leeren oder ganze Takte entfernen','Clear music or remove whole measures'],
    ['S','Legatobogen über die Phrase','Slur the phrase'],
    ['< / >','Gabel bis zur nächsten Position oder über die Auswahl','Hairpin to the next position or across the selection'],
    ['⇧ ← → / ← →','Anfang oder Ende der Linie verschieben','Move the start or end of a line'],
    ['⇧ Enter','Phrase umformen oder ganze Takte mit Tonart transponieren','Transform a phrase or transpose whole bars with key signatures'],
    [api.mac?'⌘ C / X / V':'Ctrl C / X / V','Kopieren, zum Verschieben vormerken, einsetzen','Copy, mark to move, paste'],
    [api.mac?'⌘ ⇧ X':'Ctrl Shift X','Kopierte Passage oder Takte mit dem Ziel tauschen','Exchange copied passage or bars with the destination'],
    [api.mac?'⌘ ⇧ V':'Ctrl Shift V','Einsatz und Notenwerte wählen oder Stimmen ganzer Takte zuordnen','Choose beat and durations or map voices for whole bars'],
    [api.mac?'⌘ + Klick':'Ctrl + Click','Töne, Pausen oder Zeichen gemeinsam auswählen · Enter zum Bearbeiten','Select notes, rests or markings together · Enter to edit'],
    ['R','Auswahl direkt danach wiederholen','Repeat immediately after the selection'],
    ['⌫','Gewählten Ton oder Zeichen entfernen','Remove selected pitch or marking'],
    ['‹/›','Direkt zur gewählten Zeile in score.ly','Open selected line in score.ly']
  ]){
    const row=el('div','shortcut')
    row.append(el('kbd','',key),t(de,en));nodes.push(row)
  }
  nodes.push(el('small','',t('Ziehe Noten auf eine andere Höhe und Zeichen zu ihrer Zielnote. Bögen, Gabeln, Triller- und Pedallinien haben Griffe an beiden Enden.','Drag pitches vertically and markings to a note. Slurs, hairpins, trills and pedal lines have handles at both ends.')))
  modal(t('Partitur bearbeiten','Edit score'),nodes,'shortcuts')
}
function pickTogether(match,fill){
  const group=phrase()
  const base=anchor?(group.every(printedRest)?checkedRests(index,group):pickSpan(index,[],anchor,selected)):
    picks.length?picks:[mark||{event:selected,head}]
  const sameRole=match.mark?.role===mark?.role
  const next=fill?(sameRole&&pickSpan(index,base,selected,match.event)):togglePick(index,base,match)
  if(!next){
    if(base?.length>=512&&printedRest(selected)){
      flag(t('Wähle höchstens 512 Pausen auf einmal.','Select at most 512 rests at once.'))
      return
    }
    flag(t('Wähle Notenköpfe, freie Pausen oder Zeichen derselben Art getrennt aus.',
      'Select noteheads, plain rests or one kind of marking separately.'))
    return
  }
  const point=next.find(item=>item===match.mark||(!item.role&&item.event===match.event&&item.head===match.head))||next.at(-1)
  if(!point){focus(null);return}
  focus(point.event,point.head??point.headIndex??0,false,point.role?point:null,next.length>1?next:[])
}

async function pickCommand(id,octave=false,articulation){
  if(!picks.length)return
  if(id==='pickExit'||id==='select'){focus(selected,head,false,mark);return}
  if(id==='pickReview')return similarDialog()
  if(!mark&&printedRest(selected)){
    if(id!=='pickHide')return
    const change=pickChange(index,picks,'hide')
    if(change)return previewBars(change,picks.length+t(' Pausen ausblenden',' rests to hide'))
    return
  }
  if(!mark&&id==='pickMarks'&&!articulation){
    const snapshot=index,list=picks
    const events=[...new Set(list.map(item=>item.event))]
    chooseMarking(events,value=>{
      pages.focus({preventScroll:true})
      enqueue(()=>{
        if(index===snapshot&&picks===list)return pickCommand('pickMarks',false,value)
      })
    },true)
    return
  }
  if(mark?id!=='pickErase':!['pickUp','pickDown','pickMarks'].includes(id))return
  const value=mark?'':articulation??String((id==='pickUp'?1:-1)*(octave?12:1))
  const change=pickChange(index,picks,value)
  if(!change)return
  const previous=picks,current=epoch
  await commit(change,null,0)
  if(change.action==='batchMarks'||current!==epoch||!isValid||!index)return
  // Both edits keep the head order. Revalidate each selected pitch
  // against the fresh engraving before accepting the next command.
  const restored=[]
  for(const item of previous){
    const event=index.byID.get(item.event.id),h=item.head
    const pitch=event?.pitches[h]
    if(!pitch||unpack(pitch).midi!==unpack(item.event.pitches[h]).midi+(change.semitones??0))return
    restored.push({event,head:h})
  }
  picks=restored
  draw()
}

strip.onclick=e=>{
  const b=e.target.closest('button')
  if(!b||b.disabled||b.id==='markRank')return
  pages.focus({preventScroll:true})
  const {tool:id,value,finger}=b.dataset
  if(id==='help'){help();return}
  if(picks.length){enqueue(()=>pickCommand(id,e.metaKey||e.ctrlKey));return}
  enqueue(()=>finger?setFinger(finger):value?setDuration(value):command(id,e.metaKey||e.ctrlKey,e.shiftKey))
}
$('dynamic').onchange=e=>{
  const value=e.target.value
  pages.focus({preventScroll:true})
  enqueue(()=>commit({action:'dynamic',value}))
}
$('barDynamic').onchange=e=>{
  const value=e.target.value
  e.target.value=''
  pages.focus({preventScroll:true})
  if(value)enqueue(()=>{if(block)return blockAction('barDynamic',false,value)})
}

export function handleKey(e){
  if(e.isComposing)return false
  const k=e.key.toLowerCase(), mod=e.metaKey||e.ctrlKey
  if(k==='escape'&&dragging()){cancelDrag();return true}
  if(active()&&picks.length){
    if(e.target.closest('#pickList')&&['enter',' '].includes(k))return false
    if(k===' ')return false
    if(!mark&&printedRest(selected)&&k==='v'&&!mod&&!e.altKey&&!e.shiftKey){
      if(!e.repeat)enqueue(()=>pickCommand('pickHide'))
      return true
    }
    if(!mark&&k==='s'&&e.shiftKey&&!mod&&!e.altKey){
      if(!e.repeat)enqueue(()=>pickCommand('pickMarks',false,'-.'))
      return true
    }
    const action=k==='escape'?'pickExit':k==='enter'||mod&&k==='f'?'pickReview':
      ({backspace:'pickErase',delete:'pickErase',arrowup:'pickUp',arrowdown:'pickDown'})[k]
    if(action&&!e.altKey&&(!e.repeat||k.startsWith('arrow')))enqueue(()=>pickCommand(action,mod))
    return !!action||!mod
  }
  if(active()&&!mod&&!e.altKey&&k==='v'&&(e.shiftKey||(!mark&&!anchor&&!block&&selected?.freeRest))){
    if(!e.repeat)enqueue(()=>restVisibility(!e.shiftKey))
    return true
  }
  if(active()&&mod&&e.shiftKey&&!e.altKey&&k==='g'){
    if(!e.repeat)enqueue(jumpEdit)
    return true
  }
  if(active()&&e.altKey&&e.shiftKey&&!mod&&['arrowleft','arrowright'].includes(k)){
    enqueue(()=>jumpEdit(k==='arrowleft'?1:-1))
    return true
  }
  if(!mod&&e.altKey&&e.shiftKey&&['KeyR','KeyP'].includes(e.code)&&(isValid||writing)){
    if(!e.repeat){
      if(!active())toggle(true)
      enqueue(()=>command(e.code==='KeyR'?'rhythmInput':'repitchInput'))
    }
    return true
  }
  if(!mod&&!e.altKey&&e.shiftKey&&k==='n'&&(isValid||writing)){
    if(!e.repeat){
      if(!active())toggle(true)
      enqueue(()=>command('insertInput'))
    }
    return true
  }
  if(active()&&e.altKey&&e.shiftKey&&!mod&&['arrowup','arrowdown'].includes(k)){
    enqueue(()=>stepStaff(k==='arrowup'?-1:1))
    return true
  }
  if(active()&&mod&&e.shiftKey&&!e.altKey&&k==='x'&&!mark&&!fingers&&(!block||clipboard?.streams)){
    if(!e.repeat)enqueue(()=>command('exchange'))
    return true
  }
  if(active()&&!e.altKey&&mod&&!e.shiftKey&&k==='a'){
    if(!e.repeat)enqueue(()=>{
      if(grid?.complete)selectBlock({k:0,row:0},{k:grid.labels.length-1,row:grid.rows.length-1},false)
      else flag(t('Einige Notenzeilen lassen sich nicht zuordnen.','Some staves could not be identified.'))
    })
    return true
  }
  if(active()&&!e.altKey&&e.shiftKey&&k.startsWith('arrow')&&
      (block||(!mark&&!input&&!fingers&&!anchor&&(mod||k==='arrowdown'||k==='arrowup')))){
    enqueue(()=>stepBlock(k,true))
    return true
  }
  if(active()&&block){
    if(e.altKey)return false
    if(!mod&&(k==='arrowleft'||k==='arrowright')){
      enqueue(()=>stepBlock(k,false))
      return true
    }
    const remove=k==='delete'||k==='backspace'
    const id=remove?(mod?'removeBars':'barClear'):k==='arrowdown'?'barLower':k==='arrowup'?'barRaise':
      mod?({c:'barCopy',x:'barCut',v:e.shiftKey?'barVoiceMap':'barPaste',f:'barFilter'})[k]:
      ({escape:'exitBars',enter:e.shiftKey?'barTranspose':'chooseBars',a:'barArrange',r:'barRepeat',n:'input',k:'piano',s:e.shiftKey?'staccato':null})[k]
    if(!id)return false
    if(!e.repeat)enqueue(()=>command(id,mod))
    return true
  }
  if(active()&&!mod&&!e.altKey&&((e.shiftKey&&k==='f10')||k==='contextmenu')){
    if(!e.repeat)enqueue(()=>offerSelection())
    return true
  }
  if(active()&&e.altKey&&!mod&&!e.shiftKey&&['arrowup','arrowdown'].includes(k)){
    enqueue(()=>selectChordTone(k==='arrowup'?1:-1))
    return true
  }
  if(active()&&selected&&!input&&!fingers&&!block&&!anchor&&e.altKey&&!mod&&!e.shiftKey&&['arrowleft','arrowright'].includes(k)){
    enqueue(()=>browseMark(k==='arrowright'?1:-1))
    return true
  }
  if(active()&&input&&e.altKey&&!mod&&['arrowleft','arrowright'].includes(k)){
    enqueue(()=>{
      if(!starts.length)return
      const next=startControl.selectedIndex+(k==='arrowright'?1:-1)
      if(starts[next])setStart(starts[next].offset)
    })
    return true
  }
  if(active()&&e.altKey&&!mod&&/^Digit[1-4]$/.test(e.code)){
    if(!e.repeat)enqueue(()=>switchVoice(e.code.at(-1)))
    return true
  }
  if(active()&&e.altKey&&!mod&&!e.shiftKey&&e.code==='Period'){
    if(!e.repeat)enqueue(()=>command('doubleDot'))
    return true
  }
  if(e.altKey)return false
  if(active()&&mod&&!e.shiftKey&&k==='f'&&!fingers&&(!mark||!tool('similar').hidden)){
    if(!e.repeat)enqueue(similarDialog)
    return true
  }
  if(active()&&!mod&&k==='enter'&&mark?.role==='tuplet'){
    if(!e.repeat)enqueue(()=>command('regroup'))
    return true
  }
  if(active()&&!mod&&e.shiftKey&&k==='enter'&&mark&&!tool('copyDynamics').hidden){
    if(!e.repeat)enqueue(()=>command('copyDynamics'))
    return true
  }
  if(active()&&!mod&&k==='enter'&&e.shiftKey&&!mark&&!fingers){
    if(!e.repeat)enqueue(()=>command('transform'))
    return true
  }
  if(active()&&!mod&&k==='enter'&&(!mark||mark.role==='tie')&&!anchor&&!fingers&&currentPitch()){
    if(!e.repeat)enqueue(openTies)
    return true
  }
  if(active()&&((mod&&k==='l')||(!mod&&k==='enter'&&mark?.role==='lyric'))){
    if(!e.repeat)enqueue(lyricDialog)
    return true
  }
  if(active()&&!mod&&(k==='v'||(k==='enter'&&mark?.role==='grace'))){
    if(!e.repeat)enqueue(graceDialog)
    return true
  }
  if(active()&&!mod&&k==='enter'&&mark?.signature){
    if(!e.repeat)enqueue(changeHere)
    return true
  }
  if(active()&&((mod&&k==='k'&&!e.shiftKey)||(!mod&&k==='enter'&&mark?.role==='harmony'))){
    if(!e.repeat)enqueue(harmonies)
    return true
  }
  if(active()&&((mod&&k==='t'&&!e.shiftKey)||(!mod&&k==='enter'&&mark?.role==='text'))){
    if(!e.repeat)enqueue(inscription)
    return true
  }
  if(active()&&mod&&!e.shiftKey&&/^[2-9]$/.test(k)){
    if(!e.repeat)enqueue(()=>divide(+k))
    return true
  }
  if(!mod&&k==='n'&&(isValid||writing)){
    if(!e.repeat){
      if(!active())toggle(true)
      else enqueue(()=>command(input?'select':'input'))
    }
    return true
  }
  if(active()&&mod&&!mark&&!fingers&&['c','x','v'].includes(k)&&(!e.shiftKey||k==='v')){
    if(!e.repeat)enqueue(()=>command(({c:'copy',x:'cut',v:'paste'})[k],false,e.shiftKey))
    return true
  }
  if(!active()||(mod&&!['arrowup','arrowdown'].includes(k)))return false
  if(k==='escape'){
    if(input||mark||anchor||extend||add||fingers)enqueue(()=>command('select'))
    else toggle()
    return true
  }
  if(!isValid&&!writing)return false
  if(fingers&&k===' '){
    enqueue(()=>command(e.shiftKey?'fingerPrev':'fingerNext'))
    return true
  }
  if(k==='x'&&mark&&!oppositeSide(mark))return false
  if(/^[a-h]$/.test(k)){
    if(!e.repeat)enqueue(()=>{
      if(selected?.drums)return playDrums([drumKit.find(d=>d.key===k).value],e.shiftKey)
      const step=k==='h'?'b':k
      if(mark?.role==='grace')return updateGrace({pitch:letterPitch(step,mark.event,mark.value,false)})
      if(!mark&&!anchor&&!fingers)return writePitch(step,e.shiftKey)
    })
  }else if(/^[0-7]$/.test(k)){
    if(!e.repeat)enqueue(()=>{
      if(fingers||mark?.role==='fingering')return digits.includes(k)?setFinger(k):undefined
      if(mark?.role==='grace'&&k!=='0')return updateGrace({duration:values[7-Number(k)]})
      if(!mark&&!anchor)return k==='0'?command('rest'):setDuration(values[7-Number(k)])
    })
  }
  else{
    const id={arrowleft:'prev',arrowright:'next',arrowup:'up',arrowdown:'down',
      backspace:'delete',delete:'delete',i:e.shiftKey?'ensemble':'fingers','.':'dot','+':'sharp','=':'natural','-':'flat',
      x:'flipMark',j:'enharmonic',r:'repeatMusic',t:e.shiftKey?'headTie':'tie',s:e.shiftKey?'staccato':'slur',k:'piano','<':'crescendo','>':'decrescendo'}[k]
    if(!id)return false
    if(!e.repeat||k.startsWith('arrow'))enqueue(()=>command(id,mod,e.shiftKey))
  }
  return true
}
function clearHover(){
  barHover?.remove()
  barHover=null
  hover.remove()
  over?.classList.remove('over','movable')
  over=null
}
const highlight=el('div','noteHover selectionPreview')
function offerSelection(e,choices){
  if(!isValid||!index||writing||dragging()||$('modal').open)return
  const snapshot=index
  let items,x,y
  if(e){
    const page=e.target.closest('.paper')
    if(!page)return
    const box=page.getBoundingClientRect(),i=Array.prototype.indexOf.call(pages.children,page)
    x=e.clientX
    y=e.clientY
    items=choices??objectsAt(index,i,(x-box.x)/box.width,(y-box.y)/box.height,box.width,box.height,selected)
  }else{
    if(!selected)return
    const paper=pages.children[mark?.page??selected.page]
    if(!paper)return
    const box=paper.getBoundingClientRect(),a=mark?.anchor||selected.heads[head]
    x=box.x+(a.left+a.width/2)*box.width
    y=box.y+(a.top+a.height/2)*box.height
    items=choices??objectsFor(index,{event:selected,head,mark})
  }
  if(!items.length)return
  clearHover()
  chooseObject({items,x,y,summary:doc.summary,noteIcon,pitchLabel,markName,
    preview:item=>{
      highlight.remove()
      if(!item||index!==snapshot)return
      highlight.classList.toggle('onMark',!!item.mark)
      if(item.mark)markBox(highlight,item.mark)
      else locate(highlight,item.event,item.head)
    },
    select:(item,similar=false)=>{
      if(!isValid||writing||index!==snapshot)return
      if(!active())reveal()
      input=fingers=false
      pages.focus({preventScroll:true})
      focus(item.event,item.head,false,item.mark)
      if(similar)return similarDialog()
      if(item.mark)pages.children[item.mark.page]?.querySelector('.markBox')?.scrollIntoView({block:'nearest',inline:'nearest'})
    }
  })
}
pages.addEventListener('contextmenu',e=>{
  if(!e.target.closest('.paper')||!index)return
  e.preventDefault()
  offerSelection(e)
})
function hit(e,includeBars=false){
  const page=e.target.closest('.paper')
  if(!page||!isValid||!index||writing)return
  const rect=page.getBoundingClientRect(),i=Array.prototype.indexOf.call(pages.children,page)
  const grip=e.target.closest('.spanGrip')
  if(grip&&mark)return {event:mark.event,head:0,mark,edge:grip.dataset.edge}
  const x=(e.clientX-rect.x)/rect.width
  const y=(e.clientY-rect.y)/rect.height
  const hits=!input&&!add&&!fingers&&!extend&&!e.shiftKey&&['click','pointerdown'].includes(e.type)?[]:null
  const hit=hitObject(index,i,x,y,rect.width,rect.height,(input&&!rhythmOnly())||add,selected,hits)
  const choices=ambiguousLines(hit,hits)
  if(choices)return {choices}
  if(repitching()&&hit&&!hit.event.pitches.length)delete hit.pitch
  if(!hit&&includeBars&&active()&&grid&&!input&&!add&&!fingers){
    const cell=grid.at(i,x,y)
    if(cell)return {cell}
  }
  if(input&&!repitching()&&hit?.pitch&&!add){
    hit.start=e.altKey?nearestStart(restGrid(hit.event,duration,0,inserting()),x):entryPoint(hit.event)
  }
  return hit
}
pages.addEventListener('pointermove',e=>{
  if(dragging())return
  const match=hit(e,true)
  clearHover()
  if(!match)return
  if(match.cell){barHover=hoverBar(match.cell);return}
  const {event,head:h,pitch,cy,mark:item}=match
  over=pages.children[item?.page??event.page]
  over.classList.add('over')
  hover.classList.toggle('onMark',!!item)
  delete hover.dataset.pitch
  if(item){
    if(movableMark(item)||item.role==='grace')over.classList.add('movable')
    if(item.segments!==mark?.segments)markBox(hover,item)
    return
  }
  if(pitch)hover.dataset.pitch=pitchLabel(pitch)+(match.start?.label?' · '+match.start.label:'')
  locate(hover,event,h,cy,match.start?.x)
})
pages.addEventListener('pointerleave',clearHover)
pages.addEventListener('wheel',clearHover,{passive:true})
pages.addEventListener('scorezoom',clearHover)
bindDrag({
  pick:e=>{
    if(input||add||extend||fingers||picks.length||e.shiftKey)return
    const match=hit(e,true)
    if(!match?.choices)return match
  },current:()=>index,hoverOff:clearHover,
  startRange:cell=>draftBars(grid,cell),pitchLabel,
  drop:(match,dest)=>{
    if(!isValid||writing)return
    if(match.cell)return selectBlock(dest.base,dest.edge,false)
    if(!active())reveal()
    const {event,head:h,mark:item}=match
    focus(event,h,false,item)
    const snapshot=index
    enqueue(()=>{
      if(snapshot!==index)return
      if(item?.role==='grace'&&mark===item)return updateGrace({pitch:dest})
      if(item&&mark===item)return editMark('move',dest,{edge:match.edge})
      if(!item)return commit({action:'pitch',pitch:dest},event,h)
    })
  }
})
pages.addEventListener('dblclick',e=>{
  if(!active())return
  e.stopPropagation()
  if(mark?.role==='tie'&&hit(e)?.mark===mark)enqueue(openTies)
  if(mark?.role==='tuplet'&&hit(e)?.mark===mark)enqueue(()=>transform('regroup'))
  if(mark?.role==='harmony'&&hit(e)?.mark===mark)enqueue(harmonies)
  if(mark?.role==='text'&&hit(e)?.mark===mark)enqueue(inscription)
  if(mark?.role==='grace'&&hit(e)?.mark===mark)enqueue(graceDialog)
  if(mark?.role==='lyric'&&hit(e)?.mark===mark)enqueue(lyricDialog)
  if(mark?.signature&&hit(e)?.mark===mark)enqueue(changeHere)
},true)
pages.addEventListener('click',e=>{
  if(wasDrag()){e.stopPropagation();return}
  if(!active()&&e.shiftKey)return
  const match=hit(e,true)
  // Clicking staff whitespace still delegates to measure navigation/playback.
  if(!active()&&!match)return
  e.stopPropagation()
  pages.focus({preventScroll:true})
  if(writing||!isValid)return
  if((e.metaKey||e.ctrlKey||e.shiftKey&&picks.length)&&!e.altKey&&active()&&selected){
    if(input||fingers||block){
      flag(t('Drücke zuerst Esc und wähle einen einzelnen Ton oder ein Zeichen.',
        'Press Esc and select a single pitch or marking first.'))
      return
    }
    if(!match?.event||match.choices)return
    return pickTogether(match,e.shiftKey)
  }
  if(match?.choices)return offerSelection(e,match.choices)
  if(match?.cell||(block&&e.shiftKey&&match?.event)){
    const edge=grid.corner(match.cell||match.event)
    const base=e.shiftKey&&selected?block?.base??grid.corner(anchor||selected):edge
    return selectBlock(base,edge,false)
  }
  if(!match){
    if(mark||anchor||extend||block||picks.length){focus(selected,head);return}
    if(e.target.closest('.bar'))flag(t('Klicke auf eine Note oder Pause. Für komplexe Stimmen öffne ‹/›.',
      'Click a note or rest. For complex voices use ‹/›.'))
    return
  }
  if(!active())reveal()
  const {event,head:h,pitch,mark:item}=match
  if(!pitch){
    const extending=(extend||e.shiftKey)&&!!selected
    focus(event,h,extending,extending?null:item)
    return
  }
  const chord=(add||e.shiftKey)&&event.pitches.length>0
  enqueue(()=>{
    if(index?.byID.get(event.id)!==event)return
    if(repitching())return repitch(pitch,{event,head:h})
    const change={action:chord?'add':'input',pitch,duration}
    if(match.start){
      startAt=0
      if(match.start.offset)change.offset=match.start.offset
    }
    return commit(change,event,h)
  })
},true)
