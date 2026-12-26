//! Jam invites that reach Kumo from outside: a `kumo://jam/…` link opened in another program,
//! or Join pressed on someone's Discord status.

use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::discord::{Presence, APP_ID};
use crate::jam;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    /// Missing when what came is no invite.
    pub code: Option<String>,
    /// The user has already said yes, by pressing Join. A link can be on any web page, so
    /// Kumo asks first.
    pub agreed: bool,
}

impl Invite {
    fn new(text: &str, agreed: bool) -> Self {
        Self {
            code: jam::invite_code(text),
            agreed,
        }
    }
}

/// The last invite, until the interface takes it: Kumo may only just be starting.
#[derive(Default)]
pub struct Invites(Mutex<Option<Invite>>);

#[derive(Debug, PartialEq, Eq)]
enum Asked {
    Link(Invite),
    /// Discord starts a program with `discord-<application>://` and holds the join for it.
    Discord,
}

fn asked(args: &[String]) -> Option<Asked> {
    // The first is the program itself.
    args.iter().skip(1).find_map(|arg| {
        if arg.starts_with(&format!("discord-{APP_ID}:")) {
            return Some(Asked::Discord);
        }
        arg.starts_with("kumo:")
            .then(|| Asked::Link(Invite::new(arg, false)))
    })
}

fn bring<R: Runtime>(app: &AppHandle<R>, invite: Invite) {
    let waiting = app.state::<Invites>();
    *waiting.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(invite);
    let _ = app.emit("jam://invite", ());
}

/// The arguments Kumo was started with, or those of a second start while it runs.
pub fn opened<R: Runtime>(app: &AppHandle<R>, args: &[String]) {
    match asked(args) {
        Some(Asked::Link(invite)) => bring(app, invite),
        Some(Asked::Discord) => app.state::<Presence>().listen(),
        None => {}
    }
}

/// Join was pressed on someone's status.
pub fn joined<R: Runtime>(app: &AppHandle<R>, code: &str) {
    crate::desktop::show(app);
    bring(app, Invite::new(code, true));
}

/// Links open the installed Kumo. A portable copy writes nothing about itself into Windows, and
/// neither does one that is being developed.
pub fn register() {
    #[cfg(windows)]
    if !cfg!(debug_assertions) && crate::update::portable().is_none() {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        for scheme in ["kumo".to_string(), format!("discord-{APP_ID}")] {
            if let Err(e) = crate::win::links::register(&scheme, &exe) {
                tracing::warn!("{scheme} links: {e}");
            }
        }
    }
}

#[tauri::command]
pub fn jam_take_invite(invites: State<Invites>) -> Option<Invite> {
    let mut waiting = invites.0.lock().unwrap_or_else(PoisonError::into_inner);
    waiting.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(rest: &[&str]) -> Vec<String> {
        let all = std::iter::once(&"kumo.exe").chain(rest);
        all.map(|a| a.to_string()).collect()
    }

    #[test]
    fn reads_the_invite_kumo_was_opened_with() {
        let code = jam::crypto::Invite::create().unwrap().0.code();
        let link = |code: Option<String>| {
            Some(Asked::Link(Invite {
                code,
                agreed: false,
            }))
        };
        assert_eq!(
            asked(&args(&[&format!("kumo://jam/{code}")])),
            link(Some(code.clone()))
        );
        // Browsers may put a slash behind it.
        assert_eq!(
            asked(&args(&[&format!("kumo://jam/{code}/")])),
            link(Some(code))
        );
        for wrong in ["kumo://jam/KJ1-x", "kumo://settings", "kumo:"] {
            assert_eq!(asked(&args(&[wrong])), link(None), "{wrong}");
        }
        let discord = format!("discord-{APP_ID}://");
        assert_eq!(asked(&args(&[&discord])), Some(Asked::Discord));
        assert_eq!(asked(&args(&["--autostart"])), None);
        assert_eq!(asked(&args(&[])), None);
    }
}
