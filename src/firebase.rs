use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use crate::crypto::{decrypt_json, encrypt_json, generate_salt, invite_hash, HouseKey};
use crate::models::{EncryptedEnvelope, HouseMeta, Member, MemberRole};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthUser {
    pub uid: String,
    pub email: String,
}

#[derive(Debug, Deserialize)]
struct UserDoc {
    #[serde(rename = "houseId")]
    house_id: String,
}

#[derive(Debug, Deserialize)]
struct InviteDoc {
    #[serde(rename = "houseId")]
    house_id: String,
}

#[derive(Debug, Deserialize)]
struct HouseDoc {
    salt: String,
    #[serde(rename = "metaEncrypted")]
    meta_encrypted: EncryptedEnvelope,
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = evkasaBridge, catch)]
    fn currentUser() -> Result<Option<String>, JsValue>;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = waitForAuth)]
    fn wait_for_auth_js() -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = signIn)]
    fn sign_in_js(email: &str, password: &str) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = signUp)]
    fn sign_up_js(email: &str, password: &str) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = signInWithGoogle)]
    fn sign_in_with_google_js() -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = sendPasswordReset)]
    fn send_password_reset_js(email: &str) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = signOut)]
    fn sign_out_js() -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = getDocJson)]
    fn get_doc_json_js(path: &str) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = setDocJson)]
    fn set_doc_json_js(path: &str, json_str: &str) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = addHouseMemberUid)]
    fn add_house_member_uid_js(house_id: &str, uid: &str) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = getCollectionJson)]
    fn get_collection_json_js(path: &str) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = deleteDocPath)]
    fn delete_doc_path_js(path: &str) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = evkasaBridge, js_name = newKey)]
    fn new_key_js(path: &str) -> String;
}

fn js_err(err: JsValue) -> String {
    err.as_string()
        .or_else(|| {
            js_sys::Reflect::get(&err, &JsValue::from_str("message"))
                .ok()
                .and_then(|v| v.as_string())
        })
        .unwrap_or_else(|| "Bilinmeyen Firebase hatası".into())
}

async fn await_string(p: js_sys::Promise) -> Result<String, String> {
    let val = JsFuture::from(p).await.map_err(js_err)?;
    Ok(val.as_string().unwrap_or_default())
}

async fn await_unit(p: js_sys::Promise) -> Result<(), String> {
    JsFuture::from(p).await.map_err(js_err)?;
    Ok(())
}

pub fn current_user() -> Option<AuthUser> {
    currentUser()
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
}

pub async fn wait_for_auth() -> Option<AuthUser> {
    let s = await_string(wait_for_auth_js()).await.ok()?;
    if s.is_empty() {
        None
    } else {
        serde_json::from_str(&s).ok()
    }
}

pub async fn sign_in(email: &str, password: &str) -> Result<AuthUser, String> {
    let s = await_string(sign_in_js(email, password)).await?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

pub async fn sign_up(email: &str, password: &str) -> Result<AuthUser, String> {
    let s = await_string(sign_up_js(email, password)).await?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

pub async fn sign_in_with_google() -> Result<AuthUser, String> {
    let s = await_string(sign_in_with_google_js()).await?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

pub async fn send_password_reset(email: &str) -> Result<(), String> {
    await_unit(send_password_reset_js(email)).await
}

pub async fn sign_out() -> Result<(), String> {
    await_unit(sign_out_js()).await
}

pub fn generate_record_id(house_id: &str, node: &str) -> String {
    new_key_js(&format!("houses/{house_id}/{node}"))
}

pub async fn fetch_user_house_id(uid: &str) -> Result<Option<String>, String> {
    let raw = await_string(get_doc_json_js(&format!("users/{uid}"))).await?;
    if raw.is_empty() {
        return Ok(None);
    }
    let doc: UserDoc = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    Ok(Some(doc.house_id))
}

pub async fn create_house(
    uid: &str,
    display_name: &str,
    invite_code: &str,
) -> Result<(String, HouseKey), String> {
    let house_id = new_key_js("houses");
    let salt = generate_salt();
    let key = HouseKey::derive_from_invite(invite_code, &salt)
        .map_err(|_| "Geçersiz davet kodu".to_string())?;

    let meta = HouseMeta {
        id: house_id.clone(),
        salt: salt.clone(),
        created_by: uid.to_string(),
        created_at: js_sys::Date::now() as i64,
    };
    let member = Member {
        uid: uid.to_string(),
        display_name: display_name.trim().to_string(),
        role: MemberRole::Admin,
    };
    let member_env =
        encrypt_json(&key, &member).map_err(|_| "Üye bilgisi şifrelenemedi".to_string())?;
    let meta_env =
        encrypt_json(&key, &meta).map_err(|_| "Ev bilgisi şifrelenemedi".to_string())?;

    let house_doc = serde_json::json!({
        "salt": salt,
        "metaEncrypted": meta_env,
        "memberUids": [uid],
        "createdBy": uid
    });

    await_unit(set_doc_json_js(
        &format!("houses/{house_id}"),
        &house_doc.to_string(),
    ))
    .await?;

    await_unit(set_doc_json_js(
        &format!("houses/{house_id}/members/{uid}"),
        &serde_json::to_string(&member_env).unwrap(),
    ))
    .await?;

    let hash = invite_hash(invite_code);
    let invite_doc = serde_json::json!({
        "houseId": house_id,
        "createdBy": uid
    });
    await_unit(set_doc_json_js(
        &format!("inviteIndex/{hash}"),
        &invite_doc.to_string(),
    ))
    .await?;

    let user_doc = serde_json::json!({ "houseId": house_id });
    await_unit(set_doc_json_js(
        &format!("users/{uid}"),
        &user_doc.to_string(),
    ))
    .await?;

    Ok((house_id, key))
}

pub async fn join_house(
    uid: &str,
    display_name: &str,
    invite_code: &str,
) -> Result<(String, HouseKey), String> {
    let hash = invite_hash(invite_code);
    let raw_id = await_string(get_doc_json_js(&format!("inviteIndex/{hash}"))).await?;
    if raw_id.is_empty() {
        return Err("Bu davet koduna ait bir ev bulunamadı".into());
    }
    let invite_doc: InviteDoc = serde_json::from_str(&raw_id).map_err(|e| e.to_string())?;
    let house_id = invite_doc.house_id;

    let raw_house = await_string(get_doc_json_js(&format!("houses/{house_id}"))).await?;
    if raw_house.is_empty() {
        return Err("Ev verisi bulunamadı".into());
    }
    let house_doc: HouseDoc = serde_json::from_str(&raw_house).map_err(|e| e.to_string())?;
    let key = HouseKey::derive_from_invite(invite_code, &house_doc.salt)
        .map_err(|_| "Geçersiz davet kodu".to_string())?;

    let _: HouseMeta = decrypt_json(&key, &house_doc.meta_encrypted)
        .map_err(|_| "Davet kodu hatalı veya şifre çözülemedi".to_string())?;

    let member = Member {
        uid: uid.to_string(),
        display_name: display_name.trim().to_string(),
        role: MemberRole::Member,
    };
    let member_env =
        encrypt_json(&key, &member).map_err(|_| "Üye bilgisi şifrelenemedi".to_string())?;

    await_unit(add_house_member_uid_js(&house_id, uid)).await?;
    await_unit(set_doc_json_js(
        &format!("houses/{house_id}/members/{uid}"),
        &serde_json::to_string(&member_env).unwrap(),
    ))
    .await?;

    let user_doc = serde_json::json!({ "houseId": house_id });
    await_unit(set_doc_json_js(
        &format!("users/{uid}"),
        &user_doc.to_string(),
    ))
    .await?;

    Ok((house_id, key))
}

pub async fn unlock_house_with_invite(
    house_id: &str,
    invite_code: &str,
) -> Result<HouseKey, String> {
    let raw_house = await_string(get_doc_json_js(&format!("houses/{house_id}"))).await?;
    let house_doc: HouseDoc = serde_json::from_str(&raw_house)
        .map_err(|_| "Ev anahtar verisi bulunamadı".to_string())?;
    let key = HouseKey::derive_from_invite(invite_code, &house_doc.salt)
        .map_err(|_| "Geçersiz davet kodu".to_string())?;

    let _: HouseMeta =
        decrypt_json(&key, &house_doc.meta_encrypted).map_err(|_| "Davet kodu hatalı".to_string())?;
    Ok(key)
}

pub async fn push_encrypted_record(
    house_id: &str,
    node: &str,
    record_id: &str,
    env: &EncryptedEnvelope,
) -> Result<(), String> {
    let json = serde_json::to_string(env).map_err(|e| e.to_string())?;
    await_unit(set_doc_json_js(
        &format!("houses/{house_id}/{node}/{record_id}"),
        &json,
    ))
    .await
}

pub async fn delete_record(house_id: &str, node: &str, record_id: &str) -> Result<(), String> {
    await_unit(delete_doc_path_js(&format!(
        "houses/{house_id}/{node}/{record_id}"
    )))
    .await
}

pub async fn fetch_encrypted_node(
    house_id: &str,
    node: &str,
) -> Result<Vec<(String, EncryptedEnvelope)>, String> {
    let raw = await_string(get_collection_json_js(&format!("houses/{house_id}/{node}"))).await?;
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let map: BTreeMap<String, EncryptedEnvelope> =
        serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    Ok(map.into_iter().collect())
}
