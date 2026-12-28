//! Enclosed opaque encrypted-note contract. Apache-2.0.
use serde::{Deserialize, Serialize};
pub const MAX_PAYLOAD: usize = 1_048_576;
pub const MAX_BODY: usize = MAX_PAYLOAD + 4096;
pub const MIN_TTL: u64 = 600;
pub const MAX_TTL: u64 = 2_592_000;

#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Create {
    pub payload: String,
    pub delete_after_reading: bool,
    pub ttl_in_seconds: Option<u64>,
    pub encryption_algorithm: String,
    pub serialization_format: String,
    #[serde(default="yes")]
    pub is_public: bool,
}
fn yes()->bool { true }
#[derive(Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Note {
    pub payload: String,
    pub encryption_algorithm: String,
    pub serialization_format: String,
    pub delete_after_reading: bool,
    pub is_public: bool,
    pub expires_ms: Option<u64>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Rejection { Invalid, TooLarge, Auth, Ttl, Missing, Collision, Unavailable }
pub fn accept(x: Create, now:u64, authenticated:bool, allow_no_expiration:bool)->Result<Note,Rejection>{
    if !authenticated { return Err(Rejection::Auth); }
    if x.payload.len()>MAX_PAYLOAD {return Err(Rejection::TooLarge);}
    if x.encryption_algorithm!="aes-256-gcm"||x.serialization_format!="cbor-array"||!valid_envelope(&x.payload){
        return Err(Rejection::Invalid);
    }
    let expires_ms=match x.ttl_in_seconds {
        Some(t) if (MIN_TTL..=MAX_TTL).contains(&t)=>Some(now.checked_add(t*1000).ok_or(Rejection::Invalid)?),
        Some(_)=>return Err(Rejection::Invalid),
        None if allow_no_expiration=>None,
        None=>return Err(Rejection::Ttl),
    };
    Ok(Note{payload:x.payload,encryption_algorithm:x.encryption_algorithm,serialization_format:x.serialization_format,delete_after_reading:x.delete_after_reading,is_public:x.is_public,expires_ms})
}
fn valid_envelope(s:&str)->bool {
    let Some((iv,payload))=s.split_once(':') else {return false};
    fn base64url(s:&str)->bool{s.bytes().all(|b| b.is_ascii_alphanumeric()|| matches!(b,b'-'|b'_'))}
    // Existing Web/Node client emits a 12-byte IV and an unpadded ciphertext/tag.
    // No server-side decryption or authentication; recipient authenticates GCM.
    iv.len()==16 && base64url(iv) && payload.len()>=22 && payload.len()%4!=1 && base64url(payload)
}
pub fn expired(n:&Note, now:u64)->bool{n.expires_ms.is_some_and(|t|now>=t)}
pub fn readable(n:&Note, now:u64, authenticated:bool)->bool{!expired(n,now)&&(n.is_public||authenticated)}
pub fn valid_id(id:&str)->bool{id.strip_prefix("r1_").is_some_and(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')))}

#[cfg(test)]
mod tests {
 use super::*;
 fn x()->Create{Create{payload:"abcdefghijklmnop:abcdefghijklmnopqrstuv".into(),delete_after_reading:true,ttl_in_seconds:Some(600),encryption_algorithm:"aes-256-gcm".into(),serialization_format:"cbor-array".into(),is_public:false}}
 #[test]fn auth_expiry_and_privacy(){assert!(matches!(accept(x(),0,false,false),Err(Rejection::Auth)));let n=accept(x(),100,true,false).unwrap();assert!(!readable(&n,100,false));assert!(readable(&n,600099,true));assert!(!readable(&n,600100,true));}
 #[test]fn bounds_and_algorithms(){let mut z=x();z.payload="a".repeat(MAX_PAYLOAD+1);assert!(matches!(accept(z,0,true,false),Err(Rejection::TooLarge)));let mut z=x();z.ttl_in_seconds=Some(599);assert!(matches!(accept(z,0,true,false),Err(Rejection::Invalid)));let mut z=x();z.ttl_in_seconds=None;assert!(matches!(accept(z,0,true,false),Err(Rejection::Ttl)));let mut z=x();z.encryption_algorithm="plaintext".into();assert!(matches!(accept(z,0,true,false),Err(Rejection::Invalid)));}
 #[test]fn rejects_plaintext_extra_data_and_wrong_id(){assert!(serde_json::from_str::<Create>(r#"{"payload":"x","deleteAfterReading":true,"encryptionAlgorithm":"aes-256-gcm","serializationFormat":"cbor-array","key":"secret"}"#).is_err());assert!(!valid_envelope("plaintext"));assert!(!valid_envelope("abcdefghijklmnop:aaaaaaaaaaaaaaaaaaaaaa:aaa"));assert!(valid_id(&format!("r1_{}","a".repeat(64))));assert!(!valid_id(&format!("r1_{}","G".repeat(64))));}
}
