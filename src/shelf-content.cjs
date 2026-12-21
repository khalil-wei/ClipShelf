const {searchWords,searchPriority}=require('./view-model.js');
// Only the main process keeps complete history bodies. IPC cards are bounded.
const PREVIEW_CHARS=650;
function projectItem({text='',html='',...item}){
  return {...item,text:text.slice(0,PREVIEW_CHARS),textLength:text.length,hasFormatting:!!html};
}
async function searchCooperatively(items,query,{isCurrent=()=>true,yieldControl=()=>new Promise(resolve=>setImmediate(resolve))}={}){
  if(typeof query!=='string'||query.length>4096)throw Error('搜索内容过长');
  const words=searchWords(query),matches=[];let start=0;
  while(start<items.length){
    if(!isCurrent())return [];
    let end=start,chars=0;
    do{
      const item=items[end++],priority=searchPriority(item,words);
      if(priority!==null)matches.push([item.id,priority]);
      chars+=item.text.length;
    }while(end<items.length&&end-start<32&&chars<524288);
    start=end;
    if(start<items.length)await yieldControl();
  }
  return isCurrent()?matches:[];
}
module.exports={projectItem,searchCooperatively,PREVIEW_CHARS};
