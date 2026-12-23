// The paper of PDF and SVG, and the pages as they will be printed. The choice
// is a habit of this computer, not part of the score, so it stays in the profile.
import {el,t,action,modal,imageURL,icon} from './ui.js'

const papers={a4:'A4',a3:'A3',a2:'A2',b4:'B4',letter:'Letter',legal:'Legal',tabloid:'Tabloid'}

export function chosenPaper(){
  const paper=localStorage.paper
  return {paper:Object.hasOwn(papers,paper)?paper:undefined,landscape:localStorage.landscape==='true'||undefined}
}

function select(id,label,options,value,change){
  const node=el('select')
  node.id=id
  node.setAttribute('aria-label',label)
  for(const [key,text] of options)node.append(Object.assign(el('option','',text),{value:key}))
  node.value=value
  node.addEventListener('change',()=>change(node.value))
  return node
}

export function paperChoice(changed){
  const row=el('div','paperChoice'),now=chosenPaper()
  row.append(
    select('paperSize',t('Papier','Paper'),[['',t('Papier automatisch','Automatic paper')],...Object.entries(papers)],now.paper||'',
      value=>{localStorage.paper=value;changed?.()}),
    select('paperTurn',t('Ausrichtung','Orientation'),[['false',t('Hochformat','Portrait')],['true',t('Querformat','Landscape')]],String(!!now.landscape),
      value=>{localStorage.landscape=value;changed?.()}))
  return row
}

// Pages asked for by a preview that was closed must finish before the next ones.
let last=Promise.resolve()

function arrow(id,label){
  const node=el('button')
  node.id=id
  node.setAttribute('aria-label',label)
  node.append(icon('arrow'))
  return node
}

export function printPreview(load){
  const info=el('span','printInfo'),warning=el('p','printWarning'),sheet=el('div','printSheet'),image=el('img')
  const back=arrow('printBack',t('Vorige Seite','Previous page')),next=arrow('printNext',t('Nächste Seite','Next page')),place=el('output')
  const pdf=action('PDF','format','download','primary'),svg=action('SVG','format',null,'outline')
  pdf.dataset.format='pdf';svg.dataset.format='svg'
  info.setAttribute('role','status')
  sheet.tabIndex=0
  sheet.append(image)
  let pages=[],at=0,url,open=true,running=false,wanted=false

  function show(n){
    at=Math.max(0,Math.min(n,pages.length-1))
    if(url)URL.revokeObjectURL(url)
    url=pages[at]&&imageURL(pages[at].svg)
    if(url)image.src=url;else image.removeAttribute('src')
    image.alt=t('Seite ','Page ')+(at+1)
    place.textContent=(at+1)+' / '+pages.length
    back.disabled=at===0
    next.disabled=at>=pages.length-1
  }
  // One engraving at a time. Of several quick choices only the last one counts.
  async function draw(){
    wanted=true
    if(running)return
    running=true
    sheet.setAttribute('aria-busy','true')
    pdf.disabled=svg.disabled=true
    warning.hidden=true
    info.textContent=t('Seiten werden gesetzt …','Engraving the pages…')
    let result,failure
    while(wanted&&open){
      wanted=false
      failure=result=null
      last=last.catch(()=>{}).then(()=>open&&!wanted?load(chosenPaper()):null)
      try{result=await last}catch(error){failure=error}
    }
    running=false
    if(!open)return
    sheet.removeAttribute('aria-busy')
    if(failure){
      pages=[]
      info.textContent=''
      warning.textContent=failure.message
      warning.hidden=false
      return show(0)
    }
    pages=result.pages
    pdf.disabled=svg.disabled=false
    const {width_mm:w,height_mm:h}=pages[0]
    // A page with too many staves is longer than its paper.
    info.textContent=papers[result.paper]+' · '+(result.fits?Math.round(w)+' × '+Math.round(h)+' mm · ':'')+
      pages.length+t(pages.length===1?' Seite':' Seiten',pages.length===1?' page':' pages')
    if(!result.fits){
      warning.textContent=t('Die Noten passen nicht auf dieses Papier, die Seiten werden länger. ','The music does not fit on this paper, so the pages become longer. ')+
        (result.larger?t('Nimm ','Use ')+papers[result.larger]+'.':t('Exportiere einzelne Stimmen.','Export single parts instead.'))
      warning.hidden=false
    }
    show(at)
  }

  back.addEventListener('click',()=>show(at-1))
  next.addEventListener('click',()=>show(at+1))
  sheet.addEventListener('keydown',event=>{
    const step={ArrowLeft:-1,PageUp:-1,ArrowRight:1,PageDown:1,Home:-Infinity,End:Infinity}[event.key]
    if(!step||event.metaKey||event.ctrlKey||event.altKey)return
    event.preventDefault()
    show(at+step)
  })
  const top=el('div','printBar'),bottom=el('div','printBar'),turn=el('div','printTurn')
  top.append(paperChoice(draw),info)
  turn.append(back,place,next)
  bottom.append(turn,el('div','flex'),svg,pdf)
  modal(t('Druckvorschau','Print preview'),[top,warning,sheet,bottom],'printPreview',()=>{
    open=false
    if(url)URL.revokeObjectURL(url)
  })
  show(0)
  sheet.focus()
  return draw()
}
