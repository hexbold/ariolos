// One edit usually changes one page. The main process sends that page and names
// the others, so a large score is neither copied nor drawn again for one note.
// Both sides start from the pages of the last revision that was sent.
// The positions on a page cross as one text: thousands of small objects take
// several times as long to copy into the window.
const fields=['a','role','line','col','end_col','left','top','width','height']
const sameList=(a,b,equal)=>a===b||(a?.length===b?.length&&!!a&&a.every((item,i)=>equal(item,b[i])))
const sameAnchor=(a,b)=>fields.every(key=>a[key]===b[key])&&Object.keys(a).length===Object.keys(b).length
const sameMeasure=(a,b)=>{
  const keys=Object.keys(a)
  return keys.length===Object.keys(b).length&&keys.every(key=>a[key]===b[key])
}

const asText=({measures,anchors,...page})=>({...page,places:JSON.stringify({measures,anchors})})

export function packPages(before,pages){
  return pages.map((page,i)=>{
    const old=before?.[i]
    if(!old||old.svg!==page.svg)return asText(page)
    // A new line in the source moves the addresses of a page that looks the same.
    if(old.width_mm===page.width_mm&&old.height_mm===page.height_mm&&
      sameList(old.measures,page.measures,sameMeasure)&&sameList(old.anchors,page.anchors,sameAnchor))return {same:i}
    const {svg,...rest}=page
    return asText({...rest,same:i})
  })
}

export function unpackPages(before,pages){
  return pages.map(page=>{
    const {same,places,...rest}=page
    if(places)Object.assign(rest,JSON.parse(places))
    if(same===undefined)return rest
    const old=before?.[same]
    if(!old)throw new Error('The page to reuse is missing.')
    return places?{...rest,svg:old.svg}:old
  })
}
