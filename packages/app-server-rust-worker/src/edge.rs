#![cfg(target_arch="wasm32")]
use crate::contract::*;
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::json;
use worker::*;

fn reply(value:serde_json::Value,status:u16)->worker::Result<Response>{
 let mut r=Response::from_json(&value)?.with_status(status);
 for (k,v) in [("Cache-Control","no-store, private"),("Referrer-Policy","no-referrer"),("X-Content-Type-Options","nosniff"),("X-Robots-Tag","noindex, nofollow, noarchive")] {r.headers_mut().set(k,v)?;}
 Ok(r)
}
fn reject(e:Rejection)->worker::Result<Response>{
 let (status,code,message)=match e{
 Rejection::Invalid=>(400,"server.invalid_request.body","Invalid request body"),
 Rejection::TooLarge=>(413,"note.payload_too_large","Note payload is too large"),
 Rejection::Auth=>(401,"auth.unauthorized","Unauthorized"),
 Rejection::Ttl=>(400,"note.expiration_delay_required","Expiration delay is required"),
 Rejection::Missing=>(404,"note.not_found","Note not found"),
 Rejection::Collision=>(409,"note.already_exists","Note already exists"),
 Rejection::Unavailable=>(503,"note.unavailable","Note service unavailable")};
 reply(json!({"error":{"code":code,"message":message}}),status)
}
fn auth(r:&Request)->worker::Result<bool>{Ok(r.headers().get("x-enclosed-authorized")?.as_deref()==Some("1"))}
fn bounded_type(r:&Request)->worker::Result<bool>{Ok(r.headers().get("content-type")?.is_some_and(|s|s.split(';').next().is_some_and(|x|x.trim().eq_ignore_ascii_case("application/json"))))}
async fn body(r:&mut Request)->std::result::Result<Vec<u8>,Rejection>{
 if !bounded_type(r).map_err(|_|Rejection::Invalid)?{return Err(Rejection::Invalid);}
 let mut out=Vec::new();
 let mut stream=r.stream().map_err(|_|Rejection::Invalid)?;
 while let Some(c)=stream.next().await{
 let c=c.map_err(|_|Rejection::Invalid)?;
 if c.len()>MAX_BODY-out.len(){return Err(Rejection::TooLarge);}
 out.extend(c);
 }
 Ok(out)
}
fn route(path:&str)->Option<(&str,bool)>{
 let sub=path.strip_prefix("/api/notes/")?;
 let (id,exists)=if let Some(s)=sub.strip_suffix("/exists"){(s,true)}else{(sub,false)};
 valid_id(id).then_some((id,exists))
}
#[event(fetch)]
pub async fn fetch(r:Request, env:Env,_ctx:Context)->worker::Result<Response>{
 // Only bound trusted gateway may invoke this service. No public Worker/preview routes.
 match dispatch(r,env).await{Ok(r)=>Ok(r),Err(_)=>reject(Rejection::Unavailable)}
}
async fn dispatch(mut r:Request,env:Env)->worker::Result<Response>{
 if r.url()?.query().is_some(){return reject(Rejection::Invalid);}
 let ns=env.durable_object("NOTES")?;
 if r.method()==Method::Post && r.path()=="/api/notes" {
   if !auth(&r)?{return reject(Rejection::Auth);}
   let raw=match body(&mut r).await{Ok(x)=>x,Err(e)=>return reject(e)};
   let input:Create=match serde_json::from_slice(&raw){Ok(x)=>x,Err(_)=>return reject(Rejection::Invalid)};
   let allow=env.var("ALLOW_NO_EXPIRATION").map(|v|v.to_string()=="true").unwrap_or(false);
   let note=match accept(input,Date::now().as_millis(),true,allow){Ok(n)=>n,Err(e)=>return reject(e)};
   let id=ns.unique_id()?;
   let public_id=format!("r1_{}",id.to_string());
   let mut init=RequestInit::new();
   init.with_method(Method::Post).with_body(Some(serde_json::to_string(&note)?.into()));
   let created=id.get_stub()?.fetch_with_request(Request::new_with_init("https://note.internal/create",&init)?).await?;
   if created.status_code()!=201{return reject(Rejection::Unavailable);}
   return reply(json!({"noteId":public_id}),200);
 }
 if r.method()!=Method::Get{return reject(Rejection::Missing);}
 let p=r.path();
 let Some((id,exists))=route(&p) else{return reject(Rejection::Missing);};
 let mut init=RequestInit::new();
 let headers=Headers::new();
 headers.set("x-enclosed-authorized",if auth(&r)?{"1"}else{"0"})?;
 init.with_method(Method::Get).with_headers(headers);
 let object=match ns.id_from_string(&id[3..]){Ok(x)=>x,Err(_)=>return if exists{reply(json!({"noteExists":false}),200)}else{reject(Rejection::Missing)}};
 object.get_stub()?.fetch_with_request(Request::new_with_init(if exists{"https://note.internal/exists"}else{"https://note.internal/read"},&init)?).await
}
#[durable_object]
pub struct EncryptedNote { state:State }
#[derive(Deserialize)] struct Row{body:Option<String>}

impl EncryptedNote{
 fn setup(&self)->worker::Result<()>{
  self.state.storage().sql().exec("CREATE TABLE IF NOT EXISTS note (singleton INTEGER PRIMARY KEY CHECK(singleton=1), body TEXT)",None)?;
  Ok(())
 }
 fn read(&self, now:u64, authenticated:bool, exists:bool)->worker::Result<Response>{
   let store=self.state.storage(); let sql=store.sql();
   store.transaction_sync(||{
    let row=sql.exec("SELECT body FROM note WHERE singleton=1",None)?.to_array::<Row>()?.pop();
    let Some(body)=row.and_then(|r|r.body) else{return if exists {reply(json!({"noteExists":false}),200)}else{reject(Rejection::Missing)};};
    let n:Note=serde_json::from_str(&body)?;
    if expired(&n,now){
      sql.exec("UPDATE note SET body=NULL WHERE singleton=1",None)?;
      return if exists{reply(json!({"noteExists":false}),200)}else{reject(Rejection::Missing)};
    }
    if !readable(&n,now,authenticated){return if exists{reply(json!({"noteExists":false}),200)}else{reject(Rejection::Auth)};}
    if exists{return reply(json!({"noteExists":true}),200);}
    if n.delete_after_reading{sql.exec("UPDATE note SET body=NULL WHERE singleton=1",None)?;}
    // No await in the read/consume transaction; response emitted only after commit.
    reply(json!({"note":{"payload":n.payload,"encryptionAlgorithm":n.encryption_algorithm,"serializationFormat":n.serialization_format}}),200)
   })
 }
}
impl DurableObject for EncryptedNote{
 fn new(state:State,_env:Env)->Self{Self{state}}
 async fn fetch(&self,mut r:Request)->worker::Result<Response>{
  // Internal only; Worker constructs these requests, no forwarded arbitrary path.
  match (r.method(),r.path().as_str()){
   (Method::Post,"/create")=>{
    let n:Note=r.json().await?;
    let now=Date::now().as_millis();
    self.setup()?;
    if let Some(t)=n.expires_ms {
      if t<=now{return reject(Rejection::Invalid);}
      // Schedule before commit: a crash can leave an empty alarm, never an
      // acknowledged note without an alarm. TTL is at least ten minutes.
      self.state.storage().set_alarm((t-now) as i64).await?;
    }
    let store=self.state.storage(); let sql=store.sql();
    let encoded=serde_json::to_string(&n)?;
    store.transaction_sync(||{
      if !sql.exec("SELECT body FROM note WHERE singleton=1",None)?.to_array::<Row>()?.is_empty(){return reject(Rejection::Collision);}
      sql.exec("INSERT INTO note(singleton,body) VALUES(1,?)",Some(vec![encoded.into()]))?;
      reply(json!({"stored":true}),201)
    })
   },
   (Method::Get,"/read")=>{self.setup()?;self.read(Date::now().as_millis(),auth(&r)?,false)},
   (Method::Get,"/exists")=>{self.setup()?;self.read(Date::now().as_millis(),auth(&r)?,true)},
   _=>reject(Rejection::Missing)
  }
 }
 async fn alarm(&self)->worker::Result<Response>{
   self.setup()?;
   let store=self.state.storage();let sql=store.sql();
   let now=Date::now().as_millis();
   let next=store.transaction_sync(||{
     let row=sql.exec("SELECT body FROM note WHERE singleton=1",None)?.to_array::<Row>()?.pop();
     let Some(body)=row.and_then(|r|r.body) else{return Ok(None);};
     let n:Note=serde_json::from_str(&body)?;
     if expired(&n,now){sql.exec("UPDATE note SET body=NULL WHERE singleton=1",None)?; return Ok(None);}
     Ok(n.expires_ms)
   })?;
   if let Some(t)=next{store.set_alarm(t.saturating_sub(Date::now().as_millis()).max(1) as i64).await?;}
   reply(json!({"ok":true}),200)
 }
}
