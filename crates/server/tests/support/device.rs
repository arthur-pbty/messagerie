//! Un appareil qui parle au serveur sans passer par le noyau. Le serveur ne
//! regarde pas ce que contiennent les blocs : ici, ce sont des octets quelconques.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use messagerie_core::{Method, Request, Response, Transport, login, register};
use messagerie_proto::{AccountId, ConversationId, Fixed, MessageId};
use serde_json::{Value, json};

use super::{Disk, InProcess, Recording, TestServer, open};

const PASSWORD: &str = "trois chats dorment";

/// Un appareil connecté, qui parle au serveur sans passer par le noyau.
pub struct Device {
    pub connection: InProcess,
    pub account: AccountId,
    pub id: String,
    pub token: String,
}

impl Device {
    pub async fn new_account(server: &TestServer) -> Self {
        let recording = Recording::new(server.visitor("203.0.113.1"));
        let state = register(&recording, "Léa", PASSWORD, "Chrome").await.unwrap();
        Self::seen_by(server, &recording, state.account_id)
    }

    /// Un autre appareil du même compte.
    pub async fn second(&self, server: &TestServer) -> Self {
        let recording = Recording::new(server.visitor("203.0.113.1"));
        login(&recording, &self.account.to_string(), PASSWORD, "Safari").await.unwrap();
        Self::seen_by(server, &recording, self.account)
    }

    /// Le même appareil, après un redémarrage du serveur.
    pub fn moved_to(&self, server: &TestServer) -> Self {
        let connection = server.visitor("203.0.113.1");
        Self { connection, account: self.account, id: self.id.clone(), token: self.token.clone() }
    }

    fn seen_by(server: &TestServer, recording: &Recording, account: AccountId) -> Self {
        let (request, response) = recording.exchanges().pop().unwrap();
        let text = |body: &[u8], pointer| {
            let body: Value = serde_json::from_slice(body).unwrap();
            body.pointer(pointer).unwrap().as_str().unwrap().to_owned()
        };
        let connection = server.visitor("203.0.113.1");
        let id = text(&request.body, "/device/certificate/device_id");
        Self { connection, account, id, token: text(&response.body, "/token") }
    }

    /// La réponse, ou le code de l'erreur.
    pub async fn ask(&self, method: Method, path: &str, body: Value) -> Result<Value, String> {
        let answer = self.send(method, path, body.to_string().into_bytes(), false).await?;
        Ok(if answer.is_empty() { Value::Null } else { serde_json::from_slice(&answer).unwrap() })
    }

    /// Des octets quelconques, dans les deux sens.
    pub async fn raw(&self, method: Method, path: &str, body: Vec<u8>) -> Result<Vec<u8>, String> {
        self.send(method, path, body, true).await
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Vec<u8>,
        binary: bool,
    ) -> Result<Vec<u8>, String> {
        let (path, token) = (path.to_owned(), Some(self.token.clone()));
        let response = self.connection.send(Request { method, path, token, body, binary }).await;
        let Response { status, body } = response.unwrap();
        if matches!(status, 200 | 204) { Ok(body) } else { Err(super::code(&body)) }
    }

    /// Il faut le mot de passe, donc une vraie app.
    pub async fn delete_account(&self, server: &TestServer) {
        let mut app = open(server.visitor("203.0.113.1"), &Disk::default()).await;
        app.login(&self.account.to_string(), PASSWORD, "Firefox").await.unwrap();
        app.delete_account(PASSWORD).await.unwrap();
    }

    pub async fn get(&self, path: &str) -> Result<Value, String> {
        self.ask(Method::Get, path, Value::Null).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        self.ask(Method::Post, path, body).await
    }

    pub async fn listed(&self, id: &ConversationId) -> Value {
        let changes = self.get("/v1/changes?since=0").await.unwrap();
        let listed = changes["conversations"].as_array().unwrap().iter();
        listed.clone().find(|listed| listed["id"] == id.to_string()).unwrap().clone()
    }

    /// Dépose un changement de clés après l'entrée `after`.
    pub async fn change(
        &self,
        id: &ConversationId,
        kind: &str,
        after: u64,
        members: &[&Device],
    ) -> Result<u64, String> {
        let members: Vec<_> = members.iter().map(|device| &device.id).collect();
        let mut body = json!({
            "kind": kind, "after": after, "group_info": block("groupe"), "members": members,
        });
        if kind == "change" {
            body["mls"] = block("changement").into();
        }
        let sent = self.post(&format!("/v1/conversations/{id}/changes"), body).await?;
        Ok(sent["seq"].as_u64().unwrap())
    }

    /// Envoie un message, avec une copie par compte.
    pub async fn message(
        &self,
        id: &ConversationId,
        last_change: u64,
        friend: &Device,
        text: &str,
    ) -> Result<u64, String> {
        let body = message(&MessageId::random(), last_change, [self, friend], text);
        let sent = self.post(&format!("/v1/conversations/{id}/messages"), body).await?;
        Ok(sent["seq"].as_u64().unwrap())
    }

    /// Réagit à un message, le modifie ou l'efface pour tous.
    pub async fn about(
        &self,
        id: &ConversationId,
        kind: &str,
        target: &MessageId,
        friend: &Device,
        text: &str,
    ) -> Result<u64, String> {
        let mut body = message(&MessageId::random(), 1, [self, friend], text);
        body["about"] = json!({ "message": target, "kind": kind });
        let sent = self.post(&format!("/v1/conversations/{id}/messages"), body).await?;
        Ok(sent["seq"].as_u64().unwrap())
    }

    /// L'historique, du plus récent au plus ancien : le texte de chaque copie, et
    /// celui de ses réactions.
    pub async fn history(&self, id: &ConversationId) -> Vec<(String, Vec<String>)> {
        let history = self.get(&format!("/v1/conversations/{id}/messages")).await.unwrap();
        let entries = history["entries"].as_array().unwrap().iter();
        entries
            .map(|entry| {
                let reactions = entry["reactions"].as_array().unwrap().iter();
                let mut reactions: Vec<_> =
                    reactions.map(|reaction| self.unsealed(&reaction["copy"])).collect();
                reactions.sort();
                (self.unsealed(&entry["copy"]), reactions)
            })
            .collect()
    }

    /// Le texte d'une copie faite par `message`, si elle est bien pour ce compte.
    pub fn unsealed(&self, copy: &Value) -> String {
        let text = URL_SAFE_NO_PAD.decode(copy.as_str().unwrap()).unwrap();
        let text = String::from_utf8(text).unwrap();
        text.strip_suffix(&format!(" pour {}", self.account)).unwrap().to_owned()
    }

    pub async fn entries(&self, id: &ConversationId, after: u64) -> Result<Value, String> {
        self.get(&format!("/v1/conversations/{id}/entries?after={after}")).await
    }
}

pub fn block(text: &str) -> String {
    URL_SAFE_NO_PAD.encode(text)
}

pub fn message(id: &MessageId, last_change: u64, people: [&Device; 2], text: &str) -> Value {
    let copies: serde_json::Map<_, _> = people
        .iter()
        .map(|person| {
            let copy = block(&format!("{text} pour {}", person.account));
            (person.account.to_string(), copy.into())
        })
        .collect();
    json!({ "message_id": id, "last_change": last_change, "mls": block(text), "copies": copies })
}

/// Deux amis, chacun avec un appareil, dans une discussion déjà commencée : le
/// dernier changement de clés est le numéro 1.
pub async fn friends(server: &TestServer) -> (Device, Device, ConversationId) {
    let (lea, zoe) = (Device::new_account(server).await, Device::new_account(server).await);
    let id = befriend(&lea, &zoe).await;
    assert_eq!(lea.change(&id, "start", 0, &[&lea, &zoe]).await, Ok(1));
    (lea, zoe, id)
}

pub async fn befriend(inviter: &Device, invited: &Device) -> ConversationId {
    let id = URL_SAFE_NO_PAD.encode(Fixed::<16>::random().0);
    let link = json!({ "id": id, "card": block("carte"), "sealed_secret": block("secret") });
    inviter.post("/v1/invitations", link).await.unwrap();
    let answer = json!({ "card": block("carte"), "contact": block("fiche") });
    invited.post(&format!("/v1/invitations/{id}/accept"), answer).await.unwrap();
    ConversationId::between(&inviter.account, &invited.account)
}

pub fn seqs(answer: &Value) -> Vec<u64> {
    let entries = answer["entries"].as_array().unwrap().iter();
    entries.map(|entry| entry["seq"].as_u64().unwrap()).collect()
}

pub fn refused<T>(code: &str) -> Result<T, String> {
    Err(code.to_owned())
}
