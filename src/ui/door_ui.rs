//! Logging in to a server, asking to join one, and the admin's tools.
//!
//! Everything here talks to the network or runs Argon2, so it runs as a
//! task: a thread in the desktop app, an async task in the web app. The
//! results come back through a channel and are picked up every frame.

use std::future::Future;

use super::*;
use crate::config::DoorInfo;
use crate::door::store::GithubDoor;
use crate::door::{self, JoinRequest, MemberView, Role, Session};

/// A server in the public list (`servers.json` in the app's repository).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(super) struct ServerEntry {
    pub(super) name: String,
    pub(super) door: String,
}

pub(super) enum DoorResult {
    Servers(Vec<ServerEntry>),
    Session(Result<Session, String>),
    Join(Result<JoinRequest, String>),
    Members(Result<Vec<MemberView>, String>),
    Approved(Result<MemberView, String>),
    Removed(Result<String, String>),
    Created(Result<Session, String>),
    KeyChanged(Result<(usize, Session), String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum DoorMode {
    #[default]
    Login,
    Join,
}

#[derive(Default)]
pub(super) struct DoorUi {
    pub(super) mode: DoorMode,
    servers: Vec<ServerEntry>,
    servers_asked: bool,
    /// The door repository, `owner/repo`.
    door: String,
    name: String,
    email: String,
    password: String,
    password2: String,
    join_code: Option<String>,
    error: Option<String>,
    tasks: Vec<Receiver<DoorResult>>,
    busy: bool,
    // The admin's tools.
    members: Option<Vec<MemberView>>,
    approve_code: String,
    new_key: String,
    server_name: String,
    confirm_remove: Option<String>,
    admin_message: Option<String>,
    admin_error: Option<String>,
    /// A member was removed: the key should be changed.
    key_change_due: bool,
}

impl DoorUi {
    /// Points the admin at the key change (the key is about to expire).
    pub(super) fn show_key_change(&mut self) {
        self.key_change_due = true;
        self.admin_message = Some(
            t(
                "Teamnyckeln går snart ut. Skapa en ny på GitHub och klistra in den under Byt teamnyckel nedan.",
                "The team key expires soon. Create a new one on GitHub and paste it under Change the team key below.",
            )
            .to_string(),
        );
    }
}

/// The servers listed in the app's own (public) repository.
const SERVER_LIST: &str = "servers.json";

impl App {
    /// Runs `make()` as a task and hands its result to the next frames.
    fn door_task<F>(&mut self, make: impl FnOnce() -> F + Send + 'static)
    where
        F: Future<Output = DoorResult> + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let ctx = self.ctx.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let spawned = std::thread::Builder::new()
                .name("simq-door".to_string())
                .spawn(move || {
                    let _ = tx.send(pollster::block_on(make()));
                    ctx.request_repaint();
                });
            if spawned.is_err() {
                return;
            }
        }
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tx.send(make().await);
            ctx.request_repaint();
        });
        self.door_ui.tasks.push(rx);
        self.door_ui.busy = true;
    }

    /// Picks up finished tasks. Called every frame.
    pub(super) fn poll_door(&mut self) {
        let mut results = Vec::new();
        self.door_ui.tasks.retain(|rx| match rx.try_recv() {
            Ok(result) => {
                results.push(result);
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
        });
        if self.door_ui.tasks.is_empty() {
            self.door_ui.busy = false;
        }
        for result in results {
            self.door_result(result);
        }
    }

    fn door_result(&mut self, result: DoorResult) {
        let ui = &mut self.door_ui;
        match result {
            DoorResult::Servers(servers) => {
                if ui.door.is_empty() && servers.len() == 1 {
                    ui.door = servers[0].door.clone();
                }
                ui.servers = servers;
            }
            DoorResult::Session(Ok(session)) | DoorResult::Created(Ok(session)) => {
                ui.password.clear();
                ui.password2.clear();
                ui.error = None;
                ui.admin_error = None;
                self.configure_session(session);
            }
            DoorResult::Session(Err(e)) | DoorResult::Join(Err(e)) => ui.error = Some(e),
            DoorResult::Join(Ok(request)) => {
                ui.password.clear();
                ui.password2.clear();
                ui.error = None;
                ui.join_code = Some(request.to_code());
            }
            DoorResult::Members(Ok(members)) => ui.members = Some(members),
            DoorResult::Approved(Ok(member)) => {
                ui.approve_code.clear();
                ui.admin_error = None;
                ui.admin_message = Some(if is_en() {
                    format!("{} can now log in.", member.name)
                } else {
                    format!("{} kan nu logga in.", member.name)
                });
                self.load_members();
            }
            DoorResult::Removed(Ok(name)) => {
                ui.admin_error = None;
                ui.key_change_due = true;
                ui.admin_message = Some(if is_en() {
                    format!("{name} is removed. Change the team key below, so that the old one stops working.")
                } else {
                    format!("{name} är borttagen. Byt teamnyckel nedan, så att den gamla slutar fungera.")
                });
                self.load_members();
            }
            DoorResult::KeyChanged(Ok((count, session))) => {
                ui.new_key.clear();
                ui.key_change_due = false;
                ui.admin_error = None;
                ui.admin_message = Some(if is_en() {
                    format!("The new key is in {count} box(es). Delete the old key on GitHub.")
                } else {
                    format!("Den nya nyckeln ligger i {count} låda/lådor. Ta bort den gamla nyckeln på GitHub.")
                });
                self.configure_session(session);
            }
            DoorResult::Members(Err(e))
            | DoorResult::Approved(Err(e))
            | DoorResult::Removed(Err(e))
            | DoorResult::Created(Err(e))
            | DoorResult::KeyChanged(Err(e)) => ui.admin_error = Some(e),
        }
    }

    /// Starts syncing with the team key from a login, like a pasted key.
    fn configure_session(&mut self, session: Session) {
        let token = self.token();
        self.identity_pending = Some(token);
        self.identity.error = None;
        self.identity.saved = false;
        self.handle.send(Cmd::Configure {
            token,
            display_name: session.name.clone(),
            source: Source::Login(Box::new(session)),
        });
    }

    fn load_servers(&mut self) {
        if self.door_ui.servers_asked {
            return;
        }
        self.door_ui.servers_asked = true;
        self.door_task(|| async {
            let list = GithubDoor {
                repo: update::UPDATE_REPO.to_string(),
                token: None,
            };
            use door::store::DoorStore;
            let servers = list
                .get(SERVER_LIST)
                .await
                .ok()
                .flatten()
                .and_then(|bytes| serde_json::from_slice::<Vec<ServerEntry>>(&bytes).ok())
                .unwrap_or_default()
                .into_iter()
                .filter(|s| door::valid_repo(&s.door) && !s.name.trim().is_empty())
                .collect();
            DoorResult::Servers(servers)
        });
    }

    fn load_members(&mut self) {
        let (Some(info), Some(github)) = (self.config.door.clone(), self.config.github.clone())
        else {
            return;
        };
        let team_key = format!("{}:{}", github.repo, github.token);
        self.door_task(move || async move {
            let store = GithubDoor {
                repo: info.door.clone(),
                token: Some(github.token),
            };
            DoorResult::Members(door::members(&store, &info.door, &team_key).await)
        });
    }

    /// The server part of the first-run dialog and of Settings: log in, or
    /// ask to join.
    pub(super) fn door_login_ui(&mut self, ui: &mut egui::Ui) {
        self.load_servers();
        let busy = self.door_ui.busy || self.identity_pending.is_some();

        if let Some(info) = self.config.door.clone() {
            ui.label(if is_en() {
                format!(
                    "Logged in to {} as {}",
                    one_line(&info.server_name),
                    one_line(&info.email)
                )
            } else {
                format!(
                    "Inloggad på {} som {}",
                    one_line(&info.server_name),
                    one_line(&info.email)
                )
            });
            ui.weak(t(
                "Logga in nedan för att byta server eller konto.",
                "Log in below to change server or account.",
            ));
            ui.add_space(6.0);
        }

        ui.label(RichText::new(t("Server", "Server")).strong());
        let state = &mut self.door_ui;
        let current = state
            .servers
            .iter()
            .find(|s| s.door.eq_ignore_ascii_case(state.door.trim()))
            .map(|s| s.name.clone());
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("door_server")
                .selected_text(
                    current.unwrap_or_else(|| t("Välj server…", "Choose a server…").to_string()),
                )
                .width(200.0)
                .show_ui(ui, |ui| {
                    if state.servers.is_empty() {
                        ui.weak(t("Inga servrar i listan än", "No servers in the list yet"));
                    }
                    for server in &state.servers {
                        let chosen = server.door.eq_ignore_ascii_case(state.door.trim());
                        if ui
                            .selectable_label(chosen, one_line(&server.name))
                            .clicked()
                        {
                            state.door = server.door.clone();
                            state.join_code = None;
                        }
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut state.door)
                    .hint_text(t("eller ägare/dörr-repo", "or owner/door-repo"))
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.selectable_value(&mut state.mode, DoorMode::Login, t("Logga in", "Log in"));
            ui.selectable_value(
                &mut state.mode,
                DoorMode::Join,
                t("Ansök om konto", "Ask to join"),
            );
        });
        ui.add_space(4.0);

        if state.mode == DoorMode::Join {
            ui.label(t("Namn", "Name"));
            ui.add(
                egui::TextEdit::singleline(&mut state.name)
                    .hint_text(t("t.ex. Anna Andersson", "e.g. Anna Andersson"))
                    .char_limit(MAX_NAME)
                    .desired_width(f32::INFINITY),
            );
        }
        ui.label(t("Mejl", "E-mail"));
        ui.add(
            egui::TextEdit::singleline(&mut state.email)
                .hint_text("anna@lag.se")
                .char_limit(254)
                .desired_width(f32::INFINITY),
        );
        ui.label(t("Lösenord", "Password"));
        ui.add(
            egui::TextEdit::singleline(&mut state.password)
                .password(true)
                .char_limit(200)
                .desired_width(f32::INFINITY),
        );
        if state.mode == DoorMode::Join {
            ui.label(t("Lösenord igen", "Password again"));
            ui.add(
                egui::TextEdit::singleline(&mut state.password2)
                    .password(true)
                    .char_limit(200)
                    .desired_width(f32::INFINITY),
            );
            let problem = if state.password.is_empty() {
                None
            } else if let Some(problem) = door::crypto::password_problem(&state.password) {
                Some(problem)
            } else if !state.password2.is_empty() && state.password != state.password2 {
                Some(t("Lösenorden är olika.", "The passwords differ."))
            } else {
                None
            };
            match problem {
                Some(problem) => {
                    ui.colored_label(ui.visuals().warn_fg_color, problem);
                }
                None => {
                    ui.weak(t(
                        "Minst 12 tecken. Tre eller fyra ord fungerar bra. Lösenordet lämnar aldrig datorn.",
                        "At least 12 characters. Three or four words work well. The password never leaves the computer.",
                    ));
                }
            }
        }
        ui.add_space(6.0);

        if let Some(error) = state.error.clone().or_else(|| self.identity.error.clone()) {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        let state = &mut self.door_ui;
        let filled = door::valid_repo(&state.door)
            && door::crypto::valid_email(&state.email)
            && !state.password.is_empty();
        let join_ready = filled
            && !state.name.trim().is_empty()
            && state.password == state.password2
            && door::crypto::password_problem(&state.password).is_none();
        let mode = state.mode;
        let clicked = match mode {
            DoorMode::Login => {
                theme::add_primary(ui, filled && !busy, t("Logga in", "Log in")).clicked()
            }
            DoorMode::Join => theme::add_primary(
                ui,
                join_ready && !busy,
                t("Skapa ansökan", "Make a request"),
            )
            .clicked(),
        };
        if clicked {
            let (door_repo, name, email, password) = (
                state.door.trim().to_string(),
                state.name.clone(),
                state.email.clone(),
                state.password.clone(),
            );
            state.error = None;
            state.join_code = None;
            match mode {
                DoorMode::Login => self.door_task(move || async move {
                    let store = GithubDoor {
                        repo: door_repo.clone(),
                        token: None,
                    };
                    DoorResult::Session(door::login(&store, &door_repo, &email, &password).await)
                }),
                DoorMode::Join => self.door_task(move || async move {
                    // First check that the server is there, for a clear message.
                    let store = GithubDoor {
                        repo: door_repo.clone(),
                        token: None,
                    };
                    let result = match door::read_server(&store).await {
                        Ok(_) => door::make_join_request(&door_repo, &name, &email, &password),
                        Err(e) => Err(e),
                    };
                    DoorResult::Join(result)
                }),
            }
        }
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak(t("Arbetar…", "Working…"));
            });
        }

        if let Some(code) = self.door_ui.join_code.clone() {
            ui.add_space(8.0);
            theme::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(t("Din ansökan", "Your request")).strong());
                ui.label(t(
                    "Skicka koden till lagets admin, till exempel i chatten. Den innehåller inget lösenord. När admin har släppt in dig loggar du in här med samma mejl och lösenord.",
                    "Send the code to the team's admin, for example in the chat. It holds no password. When the admin has let you in, log in here with the same e-mail and password.",
                ));
                let mut shown = code.clone();
                ui.add(
                    egui::TextEdit::multiline(&mut shown)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                );
                if ui
                    .add(self.icons.button(ui, theme::Icon::Copy, t("Kopiera koden", "Copy the code"), "").small())
                    .clicked()
                {
                    ui.ctx().copy_text(code);
                }
            });
        }
    }

    /// Settings → Server: create a server, or (for the admin) let people
    /// in, remove them and change the team key.
    pub(super) fn door_admin_ui(&mut self, ui: &mut egui::Ui) {
        let busy = self.door_ui.busy || self.identity_pending.is_some();
        if let Some(message) = &self.door_ui.admin_message {
            ui.colored_label(
                theme::status_color(Status::Done, ui.visuals().dark_mode),
                message,
            );
        }
        if let Some(error) = &self.door_ui.admin_error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        let Some(github) = self.config.github.clone() else {
            ui.weak(t(
                "Servrar bygger på GitHub. Anslut med en teamnyckel först.",
                "Servers are built on GitHub. Connect with a team key first.",
            ));
            return;
        };
        let team_key = format!("{}:{}", github.repo, github.token);
        match self.config.door.clone() {
            None => self.create_server_ui(ui, team_key, busy),
            Some(info) if info.role == Role::Admin => self.members_ui(ui, info, team_key, busy),
            Some(info) => {
                ui.label(if is_en() {
                    format!("You are a member of {}.", one_line(&info.server_name))
                } else {
                    format!("Du är medlem på {}.", one_line(&info.server_name))
                });
                ui.weak(t(
                    "Bara admin kan släppa in och ta bort medlemmar.",
                    "Only the admin can let members in and remove them.",
                ));
            }
        }
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak(t("Arbetar…", "Working…"));
            });
        }
    }

    fn create_server_ui(&mut self, ui: &mut egui::Ui, team_key: String, busy: bool) {
        ui.label(
            RichText::new(t(
                "Skapa en server för laget",
                "Create a server for the team",
            ))
            .strong(),
        );
        ui.label(t(
            "Då loggar medlemmarna in med mejl och lösenord i stället för att få teamnyckeln. Du blir admin och släpper in dem.",
            "Members then log in with e-mail and password instead of getting the team key. You become the admin and let them in.",
        ));
        ui.add_space(4.0);
        ui.weak(t(
            "1. Skapa ett tomt, publikt repo på GitHub, t.ex. lag/simq-door. Det visar bara låsta lådor, inga namn eller nycklar.\n2. Ge teamnyckeln skrivrätt till det (Contents: Read and write).\n3. Fyll i nedan. Mejl och lösenord blir ditt eget konto.",
            "1. Create an empty, public repository on GitHub, e.g. team/simq-door. It shows only locked boxes, no names or keys.\n2. Give the team key write access to it (Contents: Read and write).\n3. Fill in below. The e-mail and password become your own account.",
        ));
        ui.add_space(6.0);
        let state = &mut self.door_ui;
        ui.label(t("Serverns namn", "Server name"));
        ui.add(
            egui::TextEdit::singleline(&mut state.server_name)
                .hint_text(t("t.ex. Lag Racing", "e.g. Team Racing"))
                .char_limit(80)
                .desired_width(f32::INFINITY),
        );
        ui.label(t("Dörr-repo", "Door repository"));
        ui.add(
            egui::TextEdit::singleline(&mut state.door)
                .hint_text(t("ägare/dörr-repo", "owner/door-repo"))
                .desired_width(f32::INFINITY),
        );
        ui.label(t("Ditt namn", "Your name"));
        if state.name.is_empty() {
            state.name = self.config.display_name.clone();
        }
        ui.add(
            egui::TextEdit::singleline(&mut state.name)
                .char_limit(MAX_NAME)
                .desired_width(f32::INFINITY),
        );
        ui.label(t("Din mejl", "Your e-mail"));
        ui.add(
            egui::TextEdit::singleline(&mut state.email)
                .char_limit(254)
                .desired_width(f32::INFINITY),
        );
        ui.label(t("Ditt lösenord", "Your password"));
        ui.add(
            egui::TextEdit::singleline(&mut state.password)
                .password(true)
                .char_limit(200)
                .desired_width(f32::INFINITY),
        );
        ui.label(t("Lösenord igen", "Password again"));
        ui.add(
            egui::TextEdit::singleline(&mut state.password2)
                .password(true)
                .char_limit(200)
                .desired_width(f32::INFINITY),
        );
        let problem = door::crypto::password_problem(&state.password)
            .filter(|_| !state.password.is_empty())
            .or_else(|| {
                (!state.password2.is_empty() && state.password != state.password2)
                    .then(|| t("Lösenorden är olika.", "The passwords differ."))
            });
        if let Some(problem) = problem {
            ui.colored_label(ui.visuals().warn_fg_color, problem);
        }
        let ready = !busy
            && !state.server_name.trim().is_empty()
            && door::valid_repo(&state.door)
            && !state.name.trim().is_empty()
            && door::crypto::valid_email(&state.email)
            && state.password == state.password2
            && door::crypto::password_problem(&state.password).is_none();
        if theme::add_primary(ui, ready, t("Skapa server", "Create server")).clicked() {
            let (door_repo, server_name, name, email, password) = (
                state.door.trim().to_string(),
                state.server_name.trim().to_string(),
                state.name.trim().to_string(),
                state.email.clone(),
                state.password.clone(),
            );
            state.admin_error = None;
            self.door_task(move || async move {
                let token = team_key.split_once(':').map(|(_, t)| t.to_string());
                let store = GithubDoor {
                    repo: door_repo.clone(),
                    token,
                };
                let result = async {
                    let admin = door::make_join_request(&door_repo, &name, &email, &password)?;
                    door::create_server(&store, &server_name, &team_key, &admin, crate::sync::now_ms()).await?;
                    // Read it back as anyone would, without the key: this also
                    // shows that the door repository really is public.
                    let public = GithubDoor {
                        repo: door_repo.clone(),
                        token: None,
                    };
                    door::login(&public, &door_repo, &email, &password).await.map_err(|_| {
                        t(
                            "Servern skapades, men går inte att läsa utan nyckel. Är dörr-repot publikt?",
                            "The server was created, but cannot be read without a key. Is the door repository public?",
                        )
                        .to_string()
                    })
                }
                .await;
                DoorResult::Created(result)
            });
        }
    }

    fn members_ui(&mut self, ui: &mut egui::Ui, info: DoorInfo, team_key: String, busy: bool) {
        if self.door_ui.members.is_none() && !busy && self.door_ui.admin_error.is_none() {
            self.load_members();
        }
        ui.label(RichText::new(one_line(&info.server_name)).strong());
        ui.weak(if is_en() {
            format!("Door repository: {}", info.door)
        } else {
            format!("Dörr-repo: {}", info.door)
        });
        ui.add_space(6.0);

        theme::section(ui, t("Släpp in", "Let in"));
        ui.weak(t(
            "Klistra in ansökningskoden som personen skickade dig.",
            "Paste the join code the person sent you.",
        ));
        let state = &mut self.door_ui;
        ui.add(
            egui::TextEdit::multiline(&mut state.approve_code)
                .hint_text("simq-join:…")
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        let preview = JoinRequest::from_code(&state.approve_code).ok();
        if let Some(request) = &preview {
            ui.label(format!("{} ({})", one_line(&request.name), request.email));
        } else if !state.approve_code.trim().is_empty() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                t("Koden går inte att läsa.", "The code cannot be read."),
            );
        }
        if theme::add_primary(ui, preview.is_some() && !busy, t("Släpp in", "Let in")).clicked() {
            let (code, door_repo, key) = (
                state.approve_code.clone(),
                info.door.clone(),
                team_key.clone(),
            );
            state.admin_message = None;
            self.door_task(move || async move {
                let store = GithubDoor {
                    repo: door_repo.clone(),
                    token: key.split_once(':').map(|(_, t)| t.to_string()),
                };
                DoorResult::Approved(
                    door::approve(&store, &door_repo, &key, &code, crate::sync::now_ms()).await,
                )
            });
        }

        theme::section(ui, t("Medlemmar", "Members"));
        let mut remove: Option<(String, String)> = None;
        match self.door_ui.members.clone() {
            None => {
                ui.weak(t("Hämtar…", "Fetching…"));
            }
            Some(members) => {
                for member in &members {
                    ui.horizontal(|ui| {
                        ui.label(door::describe(member));
                        let own = member.email == info.email;
                        if own {
                            return;
                        }
                        let sure =
                            self.door_ui.confirm_remove.as_deref() == Some(member.id.as_str());
                        let label = if sure {
                            t("Säker? Ta bort", "Sure? Remove")
                        } else {
                            t("Ta bort", "Remove")
                        };
                        if ui
                            .add_enabled(!busy, egui::Button::new(label).small())
                            .clicked()
                        {
                            if sure {
                                remove = Some((member.id.clone(), member.name.clone()));
                            } else {
                                self.door_ui.confirm_remove = Some(member.id.clone());
                            }
                        }
                    });
                }
            }
        }
        if ui
            .add_enabled(
                !busy,
                egui::Button::new(t("Uppdatera listan", "Refresh the list")).small(),
            )
            .clicked()
        {
            self.load_members();
        }
        if let Some((id, name)) = remove {
            self.door_ui.confirm_remove = None;
            let (door_repo, key) = (info.door.clone(), team_key.clone());
            self.door_task(move || async move {
                let store = GithubDoor {
                    repo: door_repo,
                    token: key.split_once(':').map(|(_, t)| t.to_string()),
                };
                DoorResult::Removed(door::remove(&store, &id).await.map(|()| name))
            });
        }

        theme::section(ui, t("Byt teamnyckel", "Change the team key"));
        ui.weak(t(
            "Gör det när någon har slutat. Skapa en ny nyckel för samma datarepo på GitHub (med skrivrätt till dörr-repot också) och klistra in den här. Appen lägger den i allas lådor. Ta sedan bort den gamla på GitHub.",
            "Do this when someone has left. Create a new key for the same data repository on GitHub (with write access to the door repository too) and paste it here. The app puts it in everyone's box. Then delete the old one on GitHub.",
        ));
        if self.door_ui.key_change_due {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                t("Rekommenderas nu.", "Recommended now."),
            );
        }
        let state = &mut self.door_ui;
        ui.add(
            egui::TextEdit::singleline(&mut state.new_key)
                .password(true)
                .hint_text(t("ägare/repo:ny_token", "owner/repo:new_token"))
                .desired_width(f32::INFINITY),
        );
        let ready = !busy && crate::github::parse_team_key(&state.new_key).is_ok();
        if theme::add_primary(ui, ready, t("Byt nyckel", "Change key")).clicked() {
            let (new_key, old_key, info, name) = (
                state.new_key.trim().to_string(),
                team_key,
                info,
                self.config.display_name.clone(),
            );
            state.admin_message = None;
            self.door_task(move || async move {
                let result = async {
                    // The new key writes the boxes, so it must reach the door repository.
                    let store = GithubDoor {
                        repo: info.door.clone(),
                        token: new_key.split_once(':').map(|(_, t)| t.to_string()),
                    };
                    let count = door::change_key(&store, &info.door, &old_key, &new_key).await?;
                    Ok((
                        count,
                        Session {
                            door: info.door.clone(),
                            server_name: info.server_name.clone(),
                            team_key: new_key,
                            name,
                            email: info.email.clone(),
                            role: info.role,
                        },
                    ))
                }
                .await;
                DoorResult::KeyChanged(result)
            });
        }
    }
}
