import {$,el,t,dismiss,modal,toast} from './ui.js'
import {midiStep} from './midi-step.js'
import {heldKey} from './piano.js'

function field(label,id,values,selected){
  const node=el('label','',label),control=el('select')
  control.id=id
  for(const [key,name] of values)control.add(new Option(name,String(key)))
  control.value=String(selected)
  node.append(control)
  return [node,control]
}
const portName=port=>port.name||port.manufacturer||t('MIDI-Eingang','MIDI input')
const channels=()=>[[0,t('Alle Kanäle','All channels')],...Array.from({length:16},(_,i)=>[i+1,String(i+1)])]
const windows=()=>[[0,t('Einzeltöne','Single notes')],[35,'35 ms'],[65,'65 ms'],[110,'110 ms'],[160,'160 ms']]

// The score window owns one explicitly selected input. No device ID is
// persisted and no output, clock, controller mapping or SysEx is requested.
export function midiInput({audition,write,ready,light=heldKey}){
  const setup=$('midiSetup')
  let access,source,step,waiting,load,update,channel=0,windowMs=65,hear=true,serial=0
  const present=port=>port.state==='connected'&&access?.inputs.get(port.id)===port
  const opened=port=>present(port)&&port.connection==='open'
  const allowed=()=>ready()&&!$('modal').open&&$('busy').hidden&&!document.hidden&&document.hasFocus()&&
    !document.activeElement?.matches('input,textarea,select,[contenteditable=true]')&&
    document.querySelector('[data-cmd=play]')?.dataset.activeIcon!=='pause'
  function reset(){
    serial++
    step?.reset()
  }
  function status(){
    setup.setAttribute('aria-pressed',String(!!source))
    setup.title=source?portName(source)+' · '+(channel?t('Kanal ','Channel ')+channel:t('Alle Kanäle','All channels')):
      t('MIDI-Eingang wählen','Choose MIDI input')
    setup.setAttribute('aria-label','MIDI · '+setup.title)
  }
  function receive(event){
    if(event.currentTarget!==source)return
    if(!opened(source)){changed();return}
    if(!allowed()){reset();return}
    step.receive(event.data,event.timeStamp)
  }
  function close(port){
    if(port.connection!=='closed')port.close().catch(()=>{})
  }
  function detach(){
    reset()
    const old=source
    source=step=null
    if(old){
      old.removeEventListener('midimessage',receive)
      close(old)
    }
    status()
  }
  function stop(){
    load=null
    if(waiting)waiting=null
    if(access)access.removeEventListener('statechange',changed)
    access=null
    detach()
  }
  function changed(){
    if(waiting&&!present(waiting.port))waiting=null
    if(source&&!opened(source)){
      detach()
      toast(t('MIDI-Eingang getrennt.','MIDI input disconnected.'))
    }
    update?.()
  }
  function activate(port){
    source=port
    step=midiStep({channel,windowMs,
      onKey:(key,velocity)=>{
        light(key,velocity)
        if(hear&&velocity)audition(key,velocity)
      },
      onStart:keysPromise=>{
        if(!allowed())return
        const start=serial
        write(keysPromise,()=>serial===start&&source===port&&opened(port)&&allowed())
      },
      onError:()=>toast(t('Höchstens zwölf Töne pro Akkord.','Use up to twelve notes per chord.'))
    })
    source.addEventListener('midimessage',receive)
    status()
  }
  async function discover(){
    if(access||load)return
    const ticket=load={}
    try{
      await window.studio.midiDiscovery(true)
      if(load!==ticket)return
      const found=await navigator.requestMIDIAccess({sysex:false})
      if(found.sysexEnabled)throw new Error('Unexpected MIDI capability')
      if(load!==ticket)return
      access=found
      access.addEventListener('statechange',changed)
    }finally{
      if(load===ticket)load=null
      await window.studio.midiDiscovery(false).catch(()=>{})
    }
  }
  function open(){
    reset()
    const body=el('div','midiFields')
    const [device,port]=field(t('Eingang','Input'),'midiPort',[],'')
    const [channelsLabel,input]=field(t('Kanal','Channel'),'midiChannel',channels(),channel)
    const [grouping,delay]=field(t('Akkordfenster','Chord window'),'midiWindow',windows(),windowMs)
    const monitor=el('label','midiHear'),check=el('input')
    check.id='midiHear'
    check.type='checkbox'
    check.checked=hear
    monitor.append(check,t('Anschläge vorhören','Play notes as I press them'))
    body.append(device,channelsLabel,grouping,monitor)
    const info=el('small','',t('Gleichzeitig angeschlagene Töne bilden einen Akkord. N schreibt am Cursor mit dem gewählten Notenwert. In der Auswahl hörst du nur vor.',
      'Notes played together form a chord. Press N to write at the cursor with the chosen duration. Selection mode only previews notes.'))
    const notice=el('div','midiNotice',t('Eingänge werden gesucht …','Looking for inputs…'))
    notice.setAttribute('role','status')
    const actions=el('div','midiActions')
    const cancel=el('button','',t('Abbrechen','Cancel')),disconnect=el('button','',t('Trennen','Disconnect'))
    const connect=el('button','primary',t('Verbinden','Connect'))
    connect.id='midiConnect'
    disconnect.id='midiDisconnect'
    actions.append(disconnect,cancel,connect)
    connect.disabled=true
    disconnect.hidden=!source
    cancel.onclick=dismiss
    disconnect.onclick=()=>{stop();dismiss()}
    modal(t('MIDI-Eingabe','MIDI input'),[body,info,notice,actions],'midiDialog',()=>{
      waiting=update=null
      if(!source)stop()
      $('pages').focus({preventScroll:true})
    })
    const refresh=update=()=>{
      if(!access||waiting)return
      const old=port.value||source?.id
      const available=[...access.inputs.values()].filter(p=>p.state!=='disconnected')
      port.replaceChildren(...available.map(p=>new Option(portName(p),p.id)))
      if(available.some(p=>p.id===old))port.value=old
      port.disabled=connect.disabled=!available.length
      disconnect.hidden=!source
      notice.textContent=available.length?t('Beim Schließen der Klaviatur wird der Eingang getrennt.',
        'Closing the piano disconnects the input.'):t('Kein MIDI-Eingang gefunden. Schließe ein Keyboard an.',
        'No MIDI input found. Connect a keyboard.')
      connect.textContent=source?t('Übernehmen','Apply'):t('Verbinden','Connect')
    }
    // Choosing another device or setting while open() is pending cancels
    // that request. Only an explicit click may activate the changed selection.
    for(const control of [port,input,delay,check])control.onchange=()=>{
      if(waiting){waiting=null;refresh()}
    }
    connect.onclick=async()=>{
      const next=access?.inputs.get(port.value)
      if(!next||waiting||!present(next))return
      const ticket=waiting={port:next}
      connect.disabled=true
      function failed(){
        if(waiting!==ticket)return
        waiting=null
        refresh()
        notice.textContent=t('Der Eingang konnte nicht geöffnet werden.','Could not open this input.')
      }
      try{if(!opened(next))await next.open()}
      catch{return failed()}
      if(waiting!==ticket||port.value!==next.id||!opened(next)){
        // A newer attempt may itself be opening this same port.
        if(next!==source&&(waiting===ticket||waiting?.port!==next))close(next)
        return failed()
      }
      if(next===source){
        reset()
        source.removeEventListener('midimessage',receive)
      }else detach()
      channel=Number(input.value)
      windowMs=Number(delay.value)
      hear=check.checked
      activate(next)
      dismiss()
    }
    discover().then(()=>{if(update===refresh)refresh()}).catch(()=>{
      if(update===refresh)notice.textContent=t('MIDI-Eingänge sind gerade nicht verfügbar.','MIDI inputs are unavailable.')
    })
  }
  setup.onclick=open
  window.addEventListener('blur',reset)
  window.addEventListener('pagehide',stop)
  document.addEventListener('visibilitychange',reset)
  new MutationObserver(()=>{if($('modal').open)reset()}).observe($('modal'),{attributes:true,attributeFilter:['open']})
  return {stop,reset,status}
}
