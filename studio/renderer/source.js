import {$,el,t,modal,dismiss,action,toast} from './ui.js'
import {sourcePositions} from './source-positions.js'

// Keep the revision the user opened, even if an external editor saves while
// this dialog is open. Failed drafts stay local to the dialog.
export function editSource({file,hash,source},{index,selected,head,mark,current,navigate}){
  const positions=sourcePositions(source,index)
  const area=el('textarea')
  area.id='sourceText'
  area.spellcheck=false
  area.wrap='off'
  area.setAttribute('aria-label','score.ly')
  area.value=source
  const original=area.value, crlf=source.includes('\r\n')
  const error=el('div','errorText')
  error.id='sourceError'
  error.setAttribute('role','alert')
  const save=action(t('Prüfen & speichern','Check & save'),'saveSource',null,'primary')
  save.id='sourceSave'
  const cancel=action(t('Abbrechen','Cancel'),'dismiss')
  const show=action(t('Im Notenbild zeigen','Show in score'),'showSource')
  show.id='sourceShow'
  show.title=show.textContent+' · Alt + Enter'
  show.setAttribute('aria-keyshortcuts','Alt+Enter')
  const controls=el('div','sourceControls'),position=el('span','flex')
  controls.append(position,show,cancel,save)
  let pending=false,discard=false
  const target=()=>!pending&&current()&&area.value===original&&positions.target(area.selectionStart,area.selectionEnd,mark)
  function showInScore(){
    const hit=target()
    if(!hit){show.disabled=true;return}
    dismiss()
    navigate(hit.event,hit.head,hit.mark)
  }
  show.onclick=showInScore
  const locate=()=>{
    const before=area.value.slice(0,area.selectionStart)
    const line=before.split('\n').length
    position.textContent=t('Zeile ','Line ')+line+t('  ·  Spalte ','  ·  Column ')+(before.length-before.lastIndexOf('\n'))
    show.disabled=!target()
  }
  const jump=(n,range)=>{
    const lines=area.value.split('\n'), start=lines.slice(0,n-1).join('\n').length+(n>1?1:0)
    area.focus()
    area.setSelectionRange(range?.start??start,range?.end??(start+(lines[n-1]?.length||0)))
    area.scrollTop=Math.max(0,(n-5)*22)
    area.scrollLeft=0
    if(range&&area.scrollWidth>area.clientWidth){
      const context=document.createElement('canvas').getContext('2d')
      context.font=getComputedStyle(area).font
      const prefix=area.value.slice(start,range.start).replaceAll('\t','  ')
      area.scrollLeft=Math.max(0,context.measureText(prefix).width-area.clientWidth/2)
    }
    locate()
  }
  const guard=e=>{
    if(e.type==='click'&&!e.target.closest('[data-cmd=dismiss]'))return
    if(pending||(!discard&&area.value!==original)){
      e.preventDefault()
      e.stopImmediatePropagation()
      if(!pending){
        discard=true
        error.textContent=t('Ungespeicherte Änderungen. Zum Verwerfen erneut schließen.','Unsaved edits. Close again to discard.')
      }
    }
  }
  const dialog=$('modal')
  modal('score.ly · Strict LilyPond',[
    el('small','',t('Ariolos prüft und setzt die gesamte Partitur vor dem Speichern.','Ariolos checks and engraves the entire score before saving.')+'  ·  '+(window.studio.mac?'⌘':'Ctrl')+' ↵'),
    area,error,controls
  ],'wide sourceDialog',()=>{
    dialog.removeEventListener('cancel',guard,true)
    dialog.removeEventListener('click',guard,true)
    document.removeEventListener('selectionchange',locate)
  })
  dialog.addEventListener('cancel',guard,true)
  dialog.addEventListener('click',guard,true)
  document.addEventListener('selectionchange',locate)
  area.onselect=locate
  area.oninput=()=>{discard=false;error.textContent='';locate()}
  area.onkeydown=e=>{
    if(e.key!=='Enter'||e.isComposing)return
    if(e.metaKey||e.ctrlKey){e.preventDefault();save.click()}
    else if(e.altKey){e.preventDefault();showInScore()}
  }
  save.onclick=async()=>{
    if(pending)return
    if(area.value===original){dismiss();return}
    pending=save.disabled=area.readOnly=true
    discard=false
    error.textContent=''
    try{
      const text=crlf?area.value.replaceAll('\n','\r\n'):area.value
      await window.studio.edit({file,hash,change:{action:'source',source:text}})
      if(area.isConnected){dismiss();toast(t('Partitur gespeichert','Score saved'))}
    }catch(e){
      if(area.isConnected){
        error.textContent=e.message
        const n=/^(?:L|Line )(\d+)/.exec(e.message)
        if(n)jump(+n[1])
      }
    }finally{pending=save.disabled=area.readOnly=false}
  }
  const range=positions.selection(selected,head,mark)
  const line=range?original.slice(0,range.start).split('\n').length:selected?.sourceLine??selected?.line??1
  jump(line,range)
}
