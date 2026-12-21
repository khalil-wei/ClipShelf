const test=require('node:test');
const assert=require('node:assert/strict');
const {projectItem,searchCooperatively,PREVIEW_CHARS}=require('../src/shelf-content.cjs');
const {ShelfUpdates}=require('../src/shelf-updates.cjs');
const {ShelfSearch}=require('../src/shelf-receiver.js');
const {queryItems}=require('../src/view-model.js');
const {queryItems:queryTauriItems}=require('../rust/ui/view-model.js');

test('card IPC bounds body size but full-text search finds text past the preview',async()=>{
  const item={id:'long',text:'x'.repeat(900000)+' tail-marker',html:'<b>rich</b>',title:'片段',source:'notepad',groups:[]};
  const projected=projectItem(item);
  assert.equal(projected.text.length,PREVIEW_CHARS);assert.equal(projected.textLength,item.text.length);
  assert.equal(projected.hasFormatting,true);assert.equal(projected.html,undefined);
  assert.deepEqual(await searchCooperatively([item],'TAIL-marker 片段'),[['long',1]]);
  assert.deepEqual(await searchCooperatively([item],'missing'),[]);
  await assert.rejects(searchCooperatively([item],'x'.repeat(4097)),/过长/);
});

test('search shows body, title and source matches in order while preserving history and pinboard order within each rank',async()=>{
  const items=[
    {id:'app-new',text:'copied notes',source:'Antigravity'},
    {id:'body-new',text:'Antigravity setup',source:'Notes'},
    {id:'title',text:'setup notes',title:'Antigravity'},
    {id:'app-old',text:'copied output',source:'Antigravity'},
    {id:'body-old',text:'x'.repeat(PREVIEW_CHARS)+' Antigravity instructions'},
    {id:'unmatched',text:'unrelated'},
  ].map(item=>({...item,groups:['test-board']}));
  const matches=new Map(await searchCooperatively(items,'antigravity'));
  const cards=items.map(projectItem);
  const order=items.map(item=>item.id).reverse();
  for (const query of [queryItems,queryTauriItems]) {
    assert.deepEqual(query(cards,{matches}).map(item=>item.id),['body-new','body-old','title','app-new','app-old']);
    assert.deepEqual(query(cards,{matches,tab:'test-board',order}).map(item=>item.id),['body-old','body-new','title','app-old','app-new']);
  }
});

test('edits beyond the preview still invalidate the projected shelf revision',()=>{
  const source={id:'long',text:'x'.repeat(3000)+'A',html:'',groups:[]},updates=new ShelfUpdates();
  const snapshot=()=>({items:[projectItem(source)]});updates.full(snapshot(),[source]);
  source.text=source.text.slice(0,-1)+'B';
  assert.equal(updates.next(snapshot(),[source]).patch.upserts.length,1);
  assert.equal(updates.next(snapshot(),[source]).patch.upserts.length,0);
});
test('full-text search yields for shortcuts and cancels superseded work',async()=>{
  const items=Array.from({length:80},(_,i)=>({id:String(i),text:'x'.repeat(10000)+' marker',groups:[]}));
  let turns=0;
  assert.deepEqual(await searchCooperatively(items,'marker',{yieldControl:async()=>{turns++;}}),items.map(item=>[item.id,0]));
  assert.ok(turns>0);
  let current=true;
  assert.deepEqual(await searchCooperatively(items,'marker',{isCurrent:()=>current,yieldControl:async()=>{current=false;}}),[]);
});

test('out-of-order search replies and a cleared query cannot restore stale results',async()=>{
  const replies=[],search=new ShelfSearch({fetchMatches:()=>new Promise(resolve=>replies.push(resolve)),onResult:()=>{}});
  const turn=()=>new Promise(resolve=>setImmediate(resolve));
  search.matches('old',1);await turn();search.matches('new',1);await turn();
  replies[1]({matches:[['new',0]]});await turn();replies[0]({matches:[['old',2]]});await turn();
  assert.deepEqual([...search.matches('new',1)],[['new',0]]);
  search.matches('new',2);await turn();search.matches('',2);replies[2]({matches:[['stale',1]]});await turn();
  assert.equal(search.priorities,null);
});
