//! Logging in to a server.
//!
//! A "server" is a team: its private data repository on GitHub (where the
//! events are, synced exactly as before) and a small public "door"
//! repository. The door holds the server's name and one locked box per
//! member. A member's box holds the team key, sealed so that only the
//! member's password opens it (see `crypto`). Logging in is then: fetch your
//! box, open it with your password, and sync with the team key inside.
//!
//! Joining: the app makes a join request (a code) from your name, e-mail and
//! password; you send it to the admin, who approves it in the app, which
//! seals the team key into a new box. Removing someone means deleting their
//! box and changing the team key, which the app then seals again for everyone
//! left.
//!
//! The door repository is public, so that the app can read it without any
//! key. It shows the server's name, a hash per member and the locked boxes:
//! no names, e-mail addresses or keys.

pub mod crypto;
pub mod store;

use serde::{Deserialize, Serialize};

use crate::github::{parse_team_key, RemoteError};
use crate::i18n::{is_en, t};
use crypto::{Kdf, Locked, Sealed};

pub const SERVER_FILE: &str = "simq-door.json";
pub const MEMBERS_DIR: &str = "members";
const JOIN_PREFIX: &str = "simq-join:";

/// `simq-door.json`: what the server is called and where its data is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub v: u32,
    pub name: String,
    /// The private data repository, `owner/repo`.
    pub data_repo: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Member,
}

/// `members/<id>.json`: one member's locked box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub v: u32,
    pub id: String,
    pub salt: String,
    pub kdf: Kdf,
    pub public_key: String,
    pub role: Role,
    /// The team key, sealed to the member's public key.
    pub sealed: Sealed,
    /// The member's name and e-mail, locked with the team key.
    pub label: Locked,
    pub added_at: u64,
}

/// The name and e-mail inside a member's label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub name: String,
    pub email: String,
}

/// What a person sends the admin to be let in. Holds no secret: the public
/// half of the key pair made from the password, and who the person is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinRequest {
    pub v: u32,
    pub door: String,
    pub id: String,
    pub name: String,
    pub email: String,
    pub salt: String,
    pub kdf: Kdf,
    pub public_key: String,
}

impl JoinRequest {
    pub fn to_code(&self) -> String {
        format!(
            "{JOIN_PREFIX}{}",
            crypto::b64(serde_json::to_string(self).unwrap_or_default().as_bytes())
        )
    }

    pub fn from_code(code: &str) -> Result<JoinRequest, String> {
        let bad = || {
            t(
                "Det där är ingen ansökningskod från SimQ.",
                "That is not a join code from SimQ.",
            )
            .to_string()
        };
        let compact: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        let body = compact.strip_prefix(JOIN_PREFIX).ok_or_else(bad)?;
        let request: JoinRequest =
            serde_json::from_slice(&crypto::unb64(body)?).map_err(|_| bad())?;
        let valid = request.v == 1
            && crypto::valid_email(&request.email)
            && !request.name.trim().is_empty()
            && request.name.chars().count() <= crate::model::MAX_NAME
            && request.id == crypto::member_id(&request.door, &request.email);
        if valid {
            Ok(request)
        } else {
            Err(bad())
        }
    }
}

/// A member as the admin sees them, with the label opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberView {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: Role,
    pub added_at: u64,
}

/// What a successful login gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub door: String,
    pub server_name: String,
    /// `owner/repo:token`, the same team key as before.
    pub team_key: String,
    pub name: String,
    pub email: String,
    pub role: Role,
}

/// A door repository: `owner/repo`, the same rules as GitHub's names.
pub fn valid_repo(repo: &str) -> bool {
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && s != "."
            && s != ".."
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    matches!(repo.trim().split_once('/'), Some((owner, name)) if ok(owner) && ok(name))
}

fn aad(door: &str, id: &str) -> Vec<u8> {
    format!("{}|{id}", door.to_lowercase()).into_bytes()
}

fn member_path(id: &str) -> String {
    format!("{MEMBERS_DIR}/{id}.json")
}

fn token_of(team_key: &str) -> Result<(String, String), String> {
    parse_team_key(team_key)
}

fn remote(e: RemoteError) -> String {
    e.text()
}

/// Makes a join request. Slow: the password goes through Argon2.
pub fn make_join_request(
    door: &str,
    name: &str,
    email: &str,
    password: &str,
) -> Result<JoinRequest, String> {
    make_join_request_with(door, name, email, password, Kdf::DEFAULT)
}

fn make_join_request_with(
    door: &str,
    name: &str,
    email: &str,
    password: &str,
    kdf: Kdf,
) -> Result<JoinRequest, String> {
    if !valid_repo(door) {
        return Err(t("Välj en server.", "Choose a server.").to_string());
    }
    if name.trim().is_empty() {
        return Err(t("Ange ditt namn.", "Enter your name.").to_string());
    }
    if !crypto::valid_email(email) {
        return Err(t(
            "Ange en giltig mejladress.",
            "Enter a valid e-mail address.",
        )
        .to_string());
    }
    if let Some(problem) = crypto::password_problem(password) {
        return Err(problem.to_string());
    }
    let salt = crypto::random::<16>();
    let secret = crypto::member_secret(password, email, &salt, kdf)?;
    Ok(JoinRequest {
        v: 1,
        door: door.trim().to_string(),
        id: crypto::member_id(door.trim(), email),
        name: name.trim().to_string(),
        email: crypto::normalize_email(email),
        salt: crypto::b64(&salt),
        kdf,
        public_key: crypto::public_of(&secret),
    })
}

/// Seals the team key for a join request: the member's box.
fn member_box(
    request: &JoinRequest,
    team_key: &str,
    role: Role,
    now: u64,
) -> Result<Member, String> {
    let aad = aad(&request.door, &request.id);
    let label = serde_json::to_string(&Label {
        name: request.name.clone(),
        email: request.email.clone(),
    })
    .map_err(|e| e.to_string())?;
    Ok(Member {
        v: 1,
        id: request.id.clone(),
        salt: request.salt.clone(),
        kdf: request.kdf,
        public_key: request.public_key.clone(),
        role,
        sealed: crypto::seal(team_key.as_bytes(), &request.public_key, &aad)?,
        label: crypto::lock(&label, &token_of(team_key)?.1, &aad)?,
        added_at: now,
    })
}

fn to_json<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(value).map_err(|e| e.to_string())
}

pub async fn read_server<S: store::DoorStore>(door: &S) -> Result<ServerInfo, String> {
    let bytes = door.get(SERVER_FILE).await.map_err(remote)?.ok_or_else(|| {
        t(
            "Servern hittas inte. Kontrollera adressen, och att dörr-repot är publikt.",
            "The server cannot be found. Check the address, and that the door repository is public.",
        )
        .to_string()
    })?;
    serde_json::from_slice(&bytes).map_err(|_| {
        t(
            "Servern har ett okänt format.",
            "The server has an unknown format.",
        )
        .to_string()
    })
}

/// Logs in: fetches the member's box and opens it with the password.
pub async fn login<S: store::DoorStore>(
    door: &S,
    door_repo: &str,
    email: &str,
    password: &str,
) -> Result<Session, String> {
    let server = read_server(door).await?;
    let id = crypto::member_id(door_repo, email);
    let bytes = door
        .get(&member_path(&id))
        .await
        .map_err(remote)?
        .ok_or_else(|| {
            t(
            "Det finns inget godkänt konto med den mejladressen här. Har admin släppt in dig?",
            "There is no approved account with that e-mail address here. Has the admin let you in?",
        )
        .to_string()
        })?;
    let member: Member = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let secret = crypto::member_secret(password, email, &crypto::unb64(&member.salt)?, member.kdf)?;
    let aad = aad(door_repo, &id);
    let team_key = String::from_utf8(crypto::open(&member.sealed, &secret, &aad)?)
        .map_err(|e| e.to_string())?;
    let (repo, token) = token_of(&team_key)?;
    if !repo.eq_ignore_ascii_case(&server.data_repo) {
        return Err(t(
            "Lådan hör inte till den här servern.",
            "The box does not belong to this server.",
        )
        .to_string());
    }
    let label: Label = serde_json::from_str(&crypto::unlock(&member.label, &token, &aad)?)
        .map_err(|e| e.to_string())?;
    Ok(Session {
        door: door_repo.trim().to_string(),
        server_name: server.name,
        team_key,
        name: label.name,
        email: label.email,
        role: member.role,
    })
}

/// Creates a server: the door file and the admin's own box. `door` must be
/// writable with the team key.
pub async fn create_server<S: store::DoorStore>(
    door: &S,
    name: &str,
    team_key: &str,
    admin: &JoinRequest,
    now: u64,
) -> Result<(), String> {
    let (data_repo, _) = token_of(team_key)?;
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(t(
            "Ange ett namn på servern (högst 80 tecken).",
            "Enter a name for the server (at most 80 characters).",
        )
        .to_string());
    }
    if door.get(SERVER_FILE).await.map_err(remote)?.is_some() {
        return Err(t(
            "Det finns redan en server i det repot.",
            "There is already a server in that repository.",
        )
        .to_string());
    }
    let server = ServerInfo {
        v: 1,
        name: name.to_string(),
        data_repo,
        created_at: now,
    };
    let member = member_box(admin, team_key, Role::Admin, now)?;
    door.put(&member_path(&member.id), &to_json(&member)?, "simq: admin")
        .await
        .map_err(remote)?;
    door.put(SERVER_FILE, &to_json(&server)?, "simq: server")
        .await
        .map_err(remote)
}

/// Lets a person in: seals the team key into a box for their join request.
pub async fn approve<S: store::DoorStore>(
    door: &S,
    door_repo: &str,
    team_key: &str,
    code: &str,
    now: u64,
) -> Result<MemberView, String> {
    let request = JoinRequest::from_code(code)?;
    if !request.door.eq_ignore_ascii_case(door_repo) {
        return Err(t(
            "Ansökan gäller en annan server.",
            "The request is for another server.",
        )
        .to_string());
    }
    let member = member_box(&request, team_key, Role::Member, now)?;
    door.put(&member_path(&member.id), &to_json(&member)?, "simq: member")
        .await
        .map_err(remote)?;
    Ok(MemberView {
        id: member.id,
        name: request.name,
        email: request.email,
        role: Role::Member,
        added_at: now,
    })
}

/// Every member, with names opened with the team key.
pub async fn members<S: store::DoorStore>(
    door: &S,
    door_repo: &str,
    team_key: &str,
) -> Result<Vec<MemberView>, String> {
    let token = token_of(team_key)?.1;
    let mut out = Vec::new();
    for path in door.list(MEMBERS_DIR).await.map_err(remote)? {
        let Some(bytes) = door.get(&path).await.map_err(remote)? else {
            continue;
        };
        let Ok(member) = serde_json::from_slice::<Member>(&bytes) else {
            continue;
        };
        let label = crypto::unlock(&member.label, &token, &aad(door_repo, &member.id))
            .ok()
            .and_then(|text| serde_json::from_str::<Label>(&text).ok());
        let (name, email) = match label {
            Some(label) => (label.name, label.email),
            None => (t("(okänd)", "(unknown)").to_string(), String::new()),
        };
        out.push(MemberView {
            id: member.id,
            name,
            email,
            role: member.role,
            added_at: member.added_at,
        });
    }
    out.sort_by(|a, b| {
        (a.role != Role::Admin, a.name.to_lowercase())
            .cmp(&(b.role != Role::Admin, b.name.to_lowercase()))
    });
    Ok(out)
}

/// Removes a member's box. They can no longer log in on a new device, but
/// whoever has seen the team key still has it: change the key as well.
pub async fn remove<S: store::DoorStore>(door: &S, id: &str) -> Result<(), String> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid member".to_string());
    }
    door.delete(&member_path(id))
        .await
        .map_err(remote)
        .map(|_| ())
}

/// Changes the team key: seals the new key into every member's box and locks
/// their labels with it. Returns how many boxes were updated.
pub async fn change_key<S: store::DoorStore>(
    door: &S,
    door_repo: &str,
    old_key: &str,
    new_key: &str,
) -> Result<usize, String> {
    let (old_repo, old_token) = token_of(old_key)?;
    let (new_repo, new_token) = token_of(new_key)?;
    if !old_repo.eq_ignore_ascii_case(&new_repo) {
        return Err(t(
            "Den nya nyckeln måste gälla samma datarepo.",
            "The new key must be for the same data repository.",
        )
        .to_string());
    }
    let mut changed = 0;
    for path in door.list(MEMBERS_DIR).await.map_err(remote)? {
        let Some(bytes) = door.get(&path).await.map_err(remote)? else {
            continue;
        };
        let Ok(mut member) = serde_json::from_slice::<Member>(&bytes) else {
            continue;
        };
        let aad = aad(door_repo, &member.id);
        let label = crypto::unlock(&member.label, &old_token, &aad)?;
        member.sealed = crypto::seal(new_key.as_bytes(), &member.public_key, &aad)?;
        member.label = crypto::lock(&label, &new_token, &aad)?;
        door.put(&path, &to_json(&member)?, "simq: new key")
            .await
            .map_err(remote)?;
        changed += 1;
    }
    Ok(changed)
}

/// "Anna (anna@lag.se)", for lists.
pub fn describe(member: &MemberView) -> String {
    let role = match (member.role, is_en()) {
        (Role::Admin, true) => " · admin",
        (Role::Admin, false) => " · admin",
        _ => "",
    };
    if member.email.is_empty() {
        format!("{}{role}", member.name)
    } else {
        format!("{} ({}){role}", member.name, member.email)
    }
}

#[cfg(test)]
mod tests;
