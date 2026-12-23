export const $ = id => document.getElementById(id)
export const button = name => document.querySelector('[data-cmd="'+name+'"]')
export const el = (tag, cls, text) => {
  const node=document.createElement(tag)
  if (cls) node.className=cls
  if (text != null) node.textContent=text
  return node
}
export let english=!(localStorage.language || navigator.language).startsWith('de')
export function t(de,en) { return english ? en : de }
const paths={
  filter:'M3 5H21M6 12H18M10 19H14',
  select:'M4 3l16 9-7 1 4 7-3 1-4-7-4 5z',
  hideRest:'M3 3l18 18M9 5a12 12 0 0 1 13 7 15 15 0 0 1-3 4M6 6a17 17 0 0 0-4 6q6 10 16 6M9 9a4 4 0 0 0 6 6',
  rest:'M9 2l6 6-5 5 5 4c-9-5-9 1-4 5m1-17 1 5-2 2',
  entry:'M3 7h18M3 17h18M4 10v4m5-4v4m6-4v4m5-4v4M14 3h4l-2 2z',
  pencil:'M4 20l5-1L21 7l-4-4L5 15zM14 6l4 4M5 15l4 4',
  erase:'M3 12l6-7h12v14H9zM12 9l6 6M18 9l-6 6',
  tie:'M3 9c2 9 16 9 18 0M3 9c2 11 16 11 18 0',
  compose:'M10 17V4l3 2M10 17a4 3 0 1 1-8 0 4 3 0 1 1 8 0M18 2Q18 7 13 8Q18 9 18 14Q18 9 23 8Q18 7 18 2ZM16 16v5m-2.5-2.5h5',
  external:'M6 18 18 6M7 6H18V17',
  system:'M3 4H21V16H3ZM12 16V20M8 20H16',
  panel:'M3 4H21V20H3ZM9 4V20',
  up:'M5 11L12 4L19 11M12 4V20',
  folders:'M7 3H12L14 6H21V17H7ZM3 8V21H17',
  undo:'M9 5L3 11L9 17M3 11H15Q21 11 21 17V19',
  redo:'M15 5L21 11L15 17M21 11H9Q3 11 3 17V19',
  arrange:'M8 16V4M8 16a3 2 0 1 1-6 0 3 2 0 1 1 6 0M8 10a3 2 0 1 1-6 0 3 2 0 1 1 6 0M12 12l5-6h5M12 12l5 6h5',
  transpose:'M5 15V4M2 7l3-3 3 3M19 9V20M16 17l3 3 3-3M8 16v-6l7-2v6M8 16a2 1.6 0 1 1-4 0 2 1.6 0 1 1 4 0M15 14a2 1.6 0 1 1-4 0 2 1.6 0 1 1 4 0',
  keyboard:'M3 4H21V20H3ZM9 4V20M15 4V20M8 4V12H10V4M14 4V12H16V4',
  keys:'M2 5H22V19H2ZM5 9H6M9 9H10M13 9H14M17 9H18M5 12H6M9 12H10M13 12H14M17 12H18M7 15H16',
  chevron:'M6 9l6 6 6-6',
  settings:'M3 6H14M18 6H21M3 12H6M10 12H21M3 18H14M18 18H21M14 6a2 2 0 1 1 4 0a2 2 0 1 1-4 0M6 12a2 2 0 1 1 4 0a2 2 0 1 1-4 0M14 18a2 2 0 1 1 4 0a2 2 0 1 1-4 0',
  slur:'M2 16C6 5 18 5 22 16M2 16C6 7 18 7 22 16',
  cresc:'M21 6L3 12L21 18',
  dim:'M3 6L21 12L3 18',
  ensemble:'M4 19V9M8 19V5M12 19V2M16 19V5M20 19V9',
  duo:'M5 17V6L19 4V15M5 17a2.5 2 0 1 1-5 0a2.5 2 0 1 1 5 0M19 15a2.5 2 0 1 1-5 0a2.5 2 0 1 1 5 0',
  jazz:'M3 11V15M7 7V19M11 3V22M15 8V17M19 6V19M23 10V14',
  quartet:'M3 5H8V10H3ZM14 5H19V10H14ZM3 15H8V20H3ZM14 15H19V20H14Z',

  navigate:'M17 17l5 5M19 11a8 8 0 1 1-16 0 8 8 0 0 1 16 0',
  repeat:'M3 11V9a3 3 0 0 1 3-3h14m-4-4 4 4-4 4m5 3v2a3 3 0 0 1-3 3H4m4-4-4 4 4 4',
  repeatMusic:'M2 5v14M22 5v14M6 19 18 5M7 8a1 1 0 1 0 0-.1M17 16a1 1 0 1 0 0-.1',
  barline:'M2 5h20M2 9h20M2 13h20M2 17h20M9 5v12M14 5v12',
  pickup:'M16 3v18M10 15V4q6 4 2 7M10 15c-1-3-8-1-7 2s8 1 7-2M19 6h3m-3 6h3m-3 6h3',
  folder:'M3 19V5a1 1 0 0 1 1-1h5l2 3h9a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1ZM3 10h18',
  plus:'M5 12h14M12 5v14',minus:'M5 12h14',arrow:'M4 12h16m-6-6 6 6-6 6',
  moon:'M20 14A9 9 0 0 1 10 3a9.1 9.1 0 1 0 10 11Z',
  sun:'M8 12a4 4 0 1 1 8 0 4 4 0 0 1-8 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1M5 19l1-1M18 6l1-1',
  help:'M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M9.5 9a2.5 2.5 0 1 1 4 2.1Q12 12 12 13.5m0 3h.01',
  info:'M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M12 11v5m0-9h.01',
  package:'m3 7 9-5 9 5v10l-9 5-9-5ZM3 7l9 5 9-5m-9 5v10m-5-17 9 5',
  download:'M12 3v12M7 10l5 5 5-5M4 15v5h16v-5',
  import:'M12 3v12M7 10l5 5 5-5M4 8H2v13h20V8h-2',
  file:'M14 2H5v20h14V7ZM14 2v5h5M8 12h8M8 16h6',
  files:'M3 18V4h11M8 8h13v13H8ZM12 12h5m-5 4h4',
  play:'M7 4.5v15L19.5 12Z',pause:'M6 5h4v14H6zM14 5h4v14h-4z',
  loop:'M3 11V9a3 3 0 0 1 3-3h14m-4-4 4 4-4 4M21 13v2a3 3 0 0 1-3 3H4m4-4-4 4 4 4',
  stop:'M6 6h12v12H6z',score:'M9 17V5l12-2v12M9 9l12-2M9 17a3.5 2.5 0 1 1-7 0 3.5 2.5 0 1 1 7 0M21 15a3.5 2.5 0 1 1-7 0 3.5 2.5 0 1 1 7 0',
  clock:'M3 11a9 9 0 1 1 2 7M3 5v6h6m3-4v5l3 2',
  code:'M7 7l-5 5 5 5m10-10 5 5-5 5m-3-13-4 16',
  copy:'M9 8h12v13H9zM15 5V3H3v12h3',
  clipboard:'M8 5H5v16h14V5h-3M8 3h8v4H8zM9 12h6M9 16h4',
  join:'M3 5v14M21 5v14M6 12h12M9 9l-3 3 3 3M15 9l3 3-3 3',
  cut:'M8.2 8.2 20 20M8.2 15.8 20 4M9 6a3 3 0 1 1-6 0 3 3 0 1 1 6 0M9 18a3 3 0 1 1-6 0 3 3 0 1 1 6 0',
  switch:'M4 8h16l-4-4M20 16H4l4 4',
  volume:'M3 9h4l5-4v14l-5-4H3ZM16 9a5 5 0 0 1 0 6M19 6a9 9 0 0 1 0 12',
  mute:'M3 9h4l5-4v14l-5-4H3ZM16 10l5 5m0-5-5 5',
  close:'M6 6l12 12M6 18 18 6',refresh:'M4 9a8.5 8.5 0 0 1 15-2l1 2M20 4v5h-5m5 6a8.5 8.5 0 0 1-15 2l-1-2m0 5v-5h5',
}
export function icon(name) {
  const ns='http://www.w3.org/2000/svg'
  const node=document.createElementNS(ns,'svg'), path=document.createElementNS(ns,'path')
  node.setAttribute('viewBox','0 0 24 24')
  node.setAttribute('aria-hidden','true')
  path.setAttribute('d',paths[name])
  if(['play','stop','pause'].includes(name)) path.setAttribute('fill','currentColor')
  node.append(path)
  return node
}
export function changeIcon(node, name) {
  if(node.dataset.activeIcon===name) return
  node.querySelector('svg')?.remove()
  node.prepend(icon(name))
  node.dataset.activeIcon=name
}
export function action(label, command, symbol, cls='') {
  const node=el('button',cls,label)
  if (symbol) node.prepend(icon(symbol))
  node.dataset.cmd=command
  return node
}
export function localize(switchLang=false) {
  if(switchLang)english=!english
  document.documentElement.lang=english?'en':'de'
  if(switchLang) localStorage.language=document.documentElement.lang
  $('lang').textContent=english?'DE':'EN'
  $('lang').title=english?'Deutsch':'English'
  document.querySelectorAll('[data-l],[data-tip],[data-icon]').forEach(node=>{
    if(node.dataset.l) {
      let label=node.querySelector('span.caption')
      if(!label) { label=el('span','caption'); node.insertBefore(label,node.firstChild) }
      label.textContent=t(...node.dataset.l.split('|'))
      if(node.dataset.shortcut){
        const key=node.dataset.shortcut
        node.title=label.textContent+' · '+(window.studio.mac?'⌘':t('Strg+','Ctrl+'))+key
        node.setAttribute('aria-keyshortcuts',(window.studio.mac?'Meta+':'Control+')+key)
      }
    }
    if(node.dataset.tip) {
      node.title=t(...node.dataset.tip.split('|'))
      node.setAttribute('aria-label',node.title)
    }
    if(node.dataset.icon && !node.dataset.activeIcon) changeIcon(node,node.dataset.icon)
  })
  document.body.classList.toggle('mac',window.studio.mac)
  $('theme').options[1].text=t('Hell','Light')
  $('theme').options[2].text=t('Dunkel','Dark')
  theme()
}
const media=matchMedia('(prefers-color-scheme: dark)')
function updateTheme(){
  const choice=$('theme').value
  document.documentElement.classList.toggle('dark',choice==='system'?media.matches:choice==='dark')
}
function theme(){
  const choice=['light','dark'].includes(localStorage.theme)?localStorage.theme:'system'
  $('theme').value=choice
  changeIcon($('appearance'),{system:'system',light:'sun',dark:'moon'}[choice])
  updateTheme()
  window.studio.appearance(choice).catch(report)
}
$('theme').addEventListener('change',()=>{localStorage.theme=$('theme').value;theme()})
media.addEventListener('change',updateTheme)
let cleanup,toastTimer
export function dismiss() {
  $('modal').close()
  cleanup?.()
  cleanup=null
  $('dialogBody').replaceChildren()
}
$('modal').addEventListener('cancel',e=>{ e.preventDefault(); dismiss() })
export function modal(title,nodes,mode='',onDismiss) {
  dismiss()
  cleanup=onDismiss
  $('modal').className=mode
  $('modalTitle').textContent=title
  $('dialogBody').replaceChildren(...nodes)
  $('modal').showModal()
}
export function toast(message) {
  window.clearTimeout(toastTimer)
  $('toast').textContent=message
  $('toast').hidden=false
  toastTimer=window.setTimeout(()=>$('toast').hidden=true,3600)
}
export function report(error) {
  modal(t('Hinweis','Notice'),[el('p','errorText',error.message||String(error)),action('OK','dismiss',null,'primary')])
}
export async function busy(label,task) {
  if(!$('busy').hidden)return
  $('busy').hidden=false
  $('busy').querySelector('span').textContent=label
  try {return await task()} finally {$('busy').hidden=true}
}
export const imageURL = svg=>URL.createObjectURL(new Blob([svg],{type:'image/svg+xml'}))
export const clock = seconds=>Math.floor(seconds/60)+':'+String(Math.floor(seconds%60)).padStart(2,'0')
export const basename = path=>path?.split(/[\\/]/).at(-1)
