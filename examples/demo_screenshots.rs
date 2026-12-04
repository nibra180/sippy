//! Offline screenshot fixture. Never starts baresip or reads the user's account.
use std::sync::{Arc, atomic::AtomicBool};

use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use sippy::{
    assets::Assets,
    domain::{CallDirection, CallOutcome, HistoryEntry},
    fuge, input,
    platform::{Backend, BackendEvent, Node, NodeKind},
    session::{Action, Config, SessionHandle},
    settings::{Language, Preferences, Theme},
    storage::{AccountCredentials, Store, StoredContact},
    ui::{View, Workspace},
};

struct DemoBackend {
    incoming: bool,
    /// The incoming call is established on the next poll, so the call screen shows a running call.
    active: bool,
    registered: bool,
}

impl Backend for DemoBackend {
    fn command(&mut self, command: &str, _: &str) -> Result<String> {
        Ok(if command == "reginfo" && self.registered {
            "User Agents (1)\n<sip:204@example.com> OK".into()
        } else if command == "reginfo" {
            "User Agents (0)".into()
        } else {
            String::new()
        })
    }
    fn poll_events(&mut self) -> Result<Vec<BackendEvent>> {
        let event = |kind: &str| BackendEvent {
            kind: kind.into(),
            id: "demo-call".into(),
            peer_uri: "sip:201@example.com".into(),
            peer_display_name: "Mia Sommer".into(),
            ..Default::default()
        };
        if std::mem::take(&mut self.incoming) {
            Ok(vec![event("CALL_INCOMING")])
        } else if std::mem::take(&mut self.active) {
            Ok(vec![event("CALL_ESTABLISHED")])
        } else {
            Ok(vec![])
        }
    }
    fn discover_audio(&mut self) -> Result<Vec<Node>> {
        Ok(vec![
            Node {
                name: "demo.speakers".into(),
                description: "Desktop speakers".into(),
                kind: NodeKind::Output,
                is_default: true,
            },
            Node {
                name: "demo.headset".into(),
                description: "USB headset".into(),
                kind: NodeKind::Output,
                is_default: false,
            },
            Node {
                name: "demo.microphone".into(),
                description: "USB microphone".into(),
                kind: NodeKind::Input,
                is_default: true,
            },
        ])
    }
    fn notify(&mut self, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
    fn pause_media(&mut self) -> Result<()> {
        Ok(())
    }
    fn focus(&mut self) -> Result<()> {
        Ok(())
    }
    fn shutdown(&mut self) -> Result<()> {
        Ok(())
    }
    fn output_volume(&mut self, _: &str) -> Result<Option<f32>> {
        Ok(Some(0.65))
    }
}

/// Value after a flag such as `--theme light`.
fn option(flag: &str) -> Option<String> {
    let mut args = std::env::args();
    args.find(|arg| arg == flag)?;
    args.next()
}

fn main() -> Result<()> {
    let theme = match option("--theme").as_deref() {
        Some("light") => Theme::Light,
        _ => Theme::Dark,
    };
    let view = match option("--view").as_deref() {
        Some("contacts") => View::Contacts,
        Some("account") => View::Account,
        Some("history") => View::History,
        Some("settings") => View::Settings,
        Some("help") => View::Help,
        _ => View::Phone,
    };
    let directory = tempfile::tempdir()?;
    let store = Store::new(directory.path());
    store.ensure_config()?;
    store.save_account(&AccountCredentials {
        server: "pbx.example.com".into(),
        username: "204".into(),
        domain: "example.com".into(),
        login: "demo.team".into(),
        password: "demo-only".into(),
        secure: Some(true),
    })?;
    store.save_preferences(&Preferences {
        language: Language::English,
        theme,
    })?;
    let contacts = [
        ("Mia Sommer", "201"),
        ("Jonas Weber", "202"),
        ("Lena Fischer", "203"),
        ("Noah Berger", "205"),
        ("Reception", "200"),
        ("Support", "210"),
    ];
    for (name, extension) in contacts {
        store.add_contact(&StoredContact {
            name: name.into(),
            uri: format!("sip:{extension}@example.com"),
            params: String::new(),
        })?;
    }
    let now: DateTime<Utc> = "2026-09-28T08:42:00Z".parse()?;
    let history = contacts
        .iter()
        .enumerate()
        .map(|(i, (name, extension))| {
            let ended = now - Duration::minutes(12 + i as i64 * 37);
            let missed = i == 2;
            HistoryEntry {
                direction: if i % 2 == 0 {
                    CallDirection::Incoming
                } else {
                    CallDirection::Outgoing
                },
                outcome: if missed {
                    CallOutcome::Missed
                } else {
                    CallOutcome::Connected
                },
                peer: (*name).into(),
                target: format!("sip:{extension}@example.com"),
                started_at: Some(ended - Duration::seconds(145 + i as i64 * 31)),
                connected_at: if missed {
                    None
                } else {
                    Some(ended - Duration::seconds(132 + i as i64 * 31))
                },
                ended_at: Some(ended),
            }
        })
        .collect::<Vec<_>>();
    store.save_history(&history)?;
    let flag = |name: &str| std::env::args().any(|arg| arg == name);
    let active = flag("--active");
    let incoming = flag("--incoming") || active;
    let registered = !flag("--unregistered");
    let session = Arc::new(SessionHandle::start_with_factory(
        Config::new(directory.path()),
        Box::new(move |_| {
            Ok(Box::new(DemoBackend {
                incoming,
                active,
                registered,
            }))
        }),
        Box::new(move || now),
    )?);
    if flag("--dnd") {
        session.dispatch(Action::ToggleDnd)?;
    }
    let shutdown = session.clone();
    let interrupted = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, interrupted.clone())?;
    Application::new()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            input::init(cx);
            fuge::register_fonts(cx).expect("register Inter");
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1100.), px(760.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Sippy Demo".into()),
                        ..Default::default()
                    }),
                    app_id: Some("sippy-demo".into()),
                    window_min_size: Some(size(px(540.), px(440.))),
                    ..Default::default()
                },
                |window, cx| {
                    cx.new(|cx| {
                        let mut workspace = Workspace::new(session, interrupted, window, cx);
                        workspace.load_settings(store, cx);
                        workspace.change_view(view, window, cx);
                        workspace
                    })
                },
            )
            .expect("open demo window");
            cx.activate(true);
        });
    shutdown.request_shutdown();
    drop(directory);
    Ok(())
}
