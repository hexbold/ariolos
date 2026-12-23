// Shared by the text field and the score writer. A hyphen or an extender
// belongs to the preceding syllable. Only a separate _ takes another slot.
const unsafe=/[\p{Cc}\p{Bidi_Control}\u2028\u2029\u200b\ufeff\\{}|%$#<>]/u
const plain=/^[\p{L}\p{M}'’.,:;!?…¿¡，、。！？]+$/u
const invalid=()=>{throw new Error('Enter plain lyrics with up to 80 characters per syllable.')}
const misplaced=()=>{throw new Error('Use one hyphen or extender after a syllable.')}
const tooLong=()=>{throw new Error('A verse can contain up to 4096 syllables and 16384 characters.')}

export function validSyllable(value){
  return typeof value==='string'&&value.length<=160&&value.isWellFormed()&&!unsafe.test(value)&&
    !value.includes('"')&&(!value||/[^\s\p{Default_Ignorable_Code_Point}]/u.test(value))&&Array.from(value).length<=80
}

function line(text){
  if(typeof text!=='string'||!text.isWellFormed()||unsafe.test(text))invalid()
  if(text.length>32768||Array.from(text).length>16384)tooLong()
  return text
}

export function parseVerse(text){
  line(text)
  const items=[]
  const tokens=/\s+|"([^"]*)"|--?|[^\s"-]+/uy
  while(tokens.lastIndex<text.length){
    const token=tokens.exec(text)
    if(!token)invalid()
    const [word,quoted]=token
    if(/^\s/u.test(word))continue
    const hyphen=word==='-'||word==='--'
    // A quoted word must be a complete syllable, never a partial token.
    if(!hyphen&&token.index>0&&!/[\s-]/u.test(text[token.index-1]))invalid()
    if(hyphen||word==='__'){
      const previous=items.at(-1)
      if(!previous?.value||previous.hyphen||previous.extender)misplaced()
      if(word==='__')previous.extender=true
      else previous.hyphen=true
      continue
    }
    const value=quoted??(word==='_'?'':word)
    if(quoted===''||!validSyllable(value))invalid()
    if(items.length===4096)tooLong()
    items.push({value})
  }
  return items
}

function format(items,display){
  if(!Array.isArray(items))invalid()
  if(items.length>4096)tooLong()
  let text='',join=false
  for(const item of items){
    if(!validSyllable(item?.value))invalid()
    const {value,hyphen=false,extender=false}=item
    if(typeof hyphen!=='boolean'||typeof extender!=='boolean'||(hyphen&&extender)||(!value&&(hyphen||extender)))misplaced()
    if(text&&(!join||!value))text+=' '
    // Numbers at the end of bare words can turn into durations in the
    // score. Quoted words also protect literal hyphens and reserved tokens.
    const bare=display?!/[\s-]/u.test(value)&&value!=='_'&&value!=='__':plain.test(value)
    text+=!value?'_':bare?value:JSON.stringify(value)
    if(hyphen)text+=display?'-':' --'
    if(extender)text+=' __'
    join=display&&hyphen
  }
  return line(text)
}

export const writtenVerse=items=>format(items,false)
export const displayVerse=items=>format(items,true)

// Each slot here is a sung onset. In the score "Ah __ _ loo" needs
// three slots: the extender flag alone does not reserve the middle one.
export function useSyllableKey(items,pos,key){
  const last=items.length-1
  if(!Number.isInteger(pos)||pos<0||pos>last||![' ','-','_'].includes(key))return {items,pos}
  const next=Math.min(pos+1,last)
  if(key===' '||(key==='-'&&!items[pos].value))return {items,pos:next}
  let from=pos,dest=next
  if(key==='_'){
    // At a word, extend over the following slot. On a subsequent tap
    // the cursor is already on the next slot to include in the melisma.
    const covered=items[pos].value?pos+1:pos
    if(covered>last||items[covered].value)return {items,pos}
    from=covered-1
    while(from>=0&&!items[from].value)from--
    dest=Math.min(covered+1,last)
    if(from<0)return {items,pos:dest}
  }else if(pos===last)return {items,pos}
  const flag=key==='-'?'hyphen':'extender'
  if(items[from][flag])return {items,pos:dest}
  const {hyphen,extender,...syllable}=items[from]
  return {items:items.with(from,{...syllable,[flag]:true}),pos:dest}
}
