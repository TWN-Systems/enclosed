import { test } from 'node:test';
import assert from 'node:assert/strict';
import { encryptNote, decryptNote } from '@enclosed/lib';
const base = new URL(process.env.ENCLOSED_TEST_URL || 'http://127.0.0.1:8787');
assert(['localhost','127.0.0.1','[::1]'].includes(base.hostname), 'Local Workerd only');
const call = (path, method='GET', authorized=false, body) => fetch(new URL(path, base), {
 method, headers: {'x-enclosed-authorized': authorized?'1':'0', 'content-type':'application/json'},
 ...(body ? {body:JSON.stringify(body)}:{})
});
async function create(content, isPublic, burn) {
 const {encryptedPayload, encryptionKey}=await encryptNote({content,password:'test-only password'});
 const input={payload:encryptedPayload,deleteAfterReading:burn,ttlInSeconds:600,encryptionAlgorithm:'aes-256-gcm',serializationFormat:'cbor-array',isPublic};
 const r=await call('/api/notes','POST',true,input);assert.equal(r.status,200);
 const {noteId}=await r.json(); assert.match(noteId,/^r1_[a-f0-9]{64}$/);
 return {noteId,encryptionKey,encryptedPayload,input};
}
test('real client AES/CBOR payload, privacy and atomic consumption',async()=>{
 const a=await create('fixture private',false,true);
 const p='/api/notes/'+a.noteId;
 assert.equal((await call(p)).status,401);
 assert.deepEqual(await (await call(p+'/exists')).json(),{noteExists:false});
 assert.deepEqual(await (await call(p+'/exists','GET',true)).json(),{noteExists:true});
 const rs=await Promise.all(Array.from({length:16},()=>call(p,'GET',true)));
 assert.equal(rs.filter(r=>r.status===200).length,1); assert.equal(rs.filter(r=>r.status===404).length,15);
 const win=rs.find(r=>r.status===200);assert.match(win.headers.get('cache-control'),/no-store/);
 const {note}=await win.json();assert.equal(note.payload,a.encryptedPayload);
 assert.deepEqual(Object.keys(note).sort(),['encryptionAlgorithm','payload','serializationFormat']);
 const decoded=await decryptNote({encryptedPayload:note.payload,encryptionKey:a.encryptionKey,password:'test-only password'});
 assert.equal(decoded.note.content,'fixture private');
 assert.equal((await call(p,'GET',true)).status,404);
});
test('repeatable public retrieval, no anonymous create',async()=>{
 const a=await create('fixture public',true,false);
 const p='/api/notes/'+a.noteId;
 assert.equal((await call('/api/notes','POST',false,a.input)).status,401);
 for(let i=0;i<2;i++)assert.equal((await call(p)).status,200);
 assert.equal((await call('/api/notes','POST',true,{...a.input, key:'must-not-be-received'})).status,400);
 assert.equal((await call('/api/notes','POST',true,{...a.input,ttlInSeconds:599})).status,400);
 assert.equal((await call('/api/notes','POST',true,{...a.input,payload:'a'.repeat(1048577)})).status,413);
});
