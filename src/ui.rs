use std::{
    cell::Cell,
    ops::Range,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use chrono::{DateTime, Datelike, Local, Utc};
use gpui::{
    AnyElement, App, Bounds, Context, Div, ElementId, Empty, Entity, FocusHandle, Focusable, Hsla,
    KeyDownEvent, Keystroke, Modifiers, MouseButton, Pixels, ScrollHandle, SharedString, Stateful,
    Subscription, Task, UniformListScrollHandle, Window, canvas, div, prelude::*, px, relative,
    uniform_list,
};

use crate::{
    domain::{
        self, CallDirection, CallOutcome, CallState, Contact, HistoryEntry, RegistrationState,
    },
    fuge::{
        self, GAP, NAV_W, PAD, Palette, icons,
        type_::{self, Typeset},
        ui::{self, BtnKind, Tone},
    },
    input::{InputEvent, TextInput},
    platform::NodeKind,
    session::{Action, AudioField, SessionHandle, Snapshot},
    storage::{AccountCredentials, MAX_CONTACT_NAME, MAX_FIELD_LENGTH},
};

use crate::settings::{Language, Preferences, Theme, palette, preferences, tr};
use crate::storage::Store;

/// Five-percent steps on the wpctl scale.
const VOLUME_STEPS: i32 = 20;
const VOLUME_HOLD: Duration = Duration::from_secs(1);
const VOLUME_KNOB: f32 = 16.;
/// Content padding of the active view in the wide layout.
const PANE_PAD: f32 = 24.;
/// The dial field and the volume control share this width, so their edges line up.
const PHONE_COLUMN_WIDTH: f32 = 360.;
/// Only the tail of a long DTMF sequence stays visible above the keypad.
const MAX_DTMF_DISPLAY: usize = 24;
const SHORTCUTS: [(&str, &[(&str, &str)]); 3] = [
    (
        "Navigation",
        &[
            (
                "Ctrl+1 … Ctrl+5",
                "Opens Phone, Contacts, Account, History or Settings",
            ),
            ("Ctrl+Tab", "Next view"),
            ("Ctrl+Shift+Tab", "Previous view"),
            ("Ctrl+F", "Jumps to the contact search"),
            ("F1", "Shows this help"),
        ],
    ),
    (
        "Phone",
        &[
            ("Typing", "Enters the number, even after Esc"),
            ("Enter", "Dials the number"),
            ("0-9, * and #", "Sends DTMF while the keypad is open"),
        ],
    ),
    (
        "Text fields",
        &[
            ("Tab", "Next field"),
            ("Shift+Tab", "Previous field"),
            ("Esc", "Leaves the field and cancels a new contact"),
            ("Enter", "Saves a new contact from the address field"),
        ],
    ),
];
const KEYPAD: [(char, &str); 12] = [
    ('1', ""),
    ('2', "ABC"),
    ('3', "DEF"),
    ('4', "GHI"),
    ('5', "JKL"),
    ('6', "MNO"),
    ('7', "PQRS"),
    ('8', "TUV"),
    ('9', "WXYZ"),
    ('*', ""),
    ('0', "+"),
    ('#', ""),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Phone,
    Contacts,
    Account,
    History,
    Settings,
    /// Sits apart at the end of the navigation and outside the Ctrl+digit order.
    Help,
}

impl View {
    const ALL: [Self; 5] = [
        Self::Phone,
        Self::Contacts,
        Self::Account,
        Self::History,
        Self::Settings,
    ];
    fn icon(self) -> &'static str {
        match self {
            Self::Phone => icons::PHONE,
            Self::Contacts => icons::BOOK_USER,
            Self::Account => icons::USER_ROUND,
            Self::History => icons::HISTORY,
            Self::Settings => icons::SETTINGS,
            Self::Help => icons::CIRCLE_HELP,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Phone => "Phone",
            Self::Contacts => "Contacts",
            Self::Account => "Account",
            Self::History => "History",
            Self::Settings => "Settings",
            Self::Help => "Help",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Dial,
    Search,
    ContactName,
    ContactUri,
    Account(usize),
}

pub struct Workspace {
    session: Arc<SessionHandle>,
    settings_store: Option<Store>,
    settings_error: String,
    snapshot: Arc<Snapshot>,
    focus: FocusHandle,
    active: View,
    dial: Entity<TextInput>,
    search: Entity<TextInput>,
    contact_name: Entity<TextInput>,
    contact_uri: Entity<TextInput>,
    account: [Entity<TextInput>; 5],
    account_secure: bool,
    account_dirty: bool,
    account_cursor: usize,
    filtered_contacts: Vec<usize>,
    contact_cursor: usize,
    history_cursor: usize,
    audio_field: usize,
    audio_cursors: [usize; 3],
    contact_scroll: UniformListScrollHandle,
    history_scroll: UniformListScrollHandle,
    audio_scroll: [ScrollHandle; 3],
    adding_contact: bool,
    keypad_open: bool,
    dtmf_digits: String,
    focus_pending: bool,
    quit_pending: bool,
    volume_request: Option<(f32, Instant)>,
    /// Painted slider bounds; a click maps its x position onto the volume.
    volume_bounds: Rc<Cell<Bounds<Pixels>>>,
    dispatch_error: String,
    _subscriptions: Vec<Subscription>,
    _poll: Task<()>,
}

impl Workspace {
    pub fn new(
        session: Arc<SessionHandle>,
        interrupted: Arc<AtomicBool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let snapshot = session.shared_snapshot();
        let dial = cx.new(|cx| {
            TextInput::new(
                "Number or SIP address",
                domain::MAX_DIAL_TARGET_LENGTH,
                false,
                cx,
            )
            .large()
        });
        let search = cx.new(|cx| TextInput::new("Search contacts", MAX_FIELD_LENGTH, false, cx));
        let contact_name =
            cx.new(|cx| TextInput::new("Display name", MAX_CONTACT_NAME, false, cx).on_card());
        let contact_uri = cx.new(|cx| {
            TextInput::new("sip:user@example.com", MAX_FIELD_LENGTH, false, cx).on_card()
        });
        let placeholders = [
            "pbx.example.com",
            "Extension",
            "Defaults to server",
            "Defaults to user",
            "Leave blank to keep saved password",
        ];
        let account: [Entity<TextInput>; 5] = std::array::from_fn(|i| {
            cx.new(|cx| TextInput::new(placeholders[i], MAX_FIELD_LENGTH, i == 4, cx).on_card())
        });
        let mut subscriptions = Vec::new();
        for (field, input) in [
            (Field::Dial, &dial),
            (Field::Search, &search),
            (Field::ContactName, &contact_name),
            (Field::ContactUri, &contact_uri),
        ]
        .into_iter()
        .chain(
            account
                .iter()
                .enumerate()
                .map(|(i, input)| (Field::Account(i), input)),
        ) {
            subscriptions.push(cx.subscribe_in(
                input,
                window,
                move |this, _, event, window, cx| this.input_event(field, event, window, cx),
            ));
        }
        let focus = cx.focus_handle();
        window.focus(&focus);
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |this, cx| {
                if this.snapshot.state.call_state != CallState::Idle {
                    this.quit_pending = true;
                    window.focus(&this.focus);
                    cx.notify();
                    false
                } else {
                    true
                }
            })
            .unwrap_or(true)
        });
        let watch_session = session.clone();
        let mut seen = snapshot.revision;
        let mut running = snapshot.running;
        let poll = cx.spawn(async move |this, cx| {
            loop {
                if interrupted.load(Ordering::Relaxed) || !running {
                    let _ = this.update(cx, |this, cx| {
                        this.refresh(cx);
                        cx.quit();
                    });
                    break;
                }
                let next_revision = watch_session.wait_for_revision(seen).await;
                let Ok(done) = this.update(cx, |this, cx| {
                    this.refresh(cx);
                    running = this.snapshot.running;
                    let stop =
                        interrupted.load(Ordering::Relaxed) || !running || next_revision == seen;
                    if stop {
                        cx.quit();
                    }
                    seen = this.snapshot.revision;
                    stop
                }) else {
                    break;
                };
                if done {
                    break;
                }
            }
        });
        let mut this = Self {
            session,
            settings_store: None,
            settings_error: String::new(),
            snapshot,
            focus,
            active: View::Phone,
            dial,
            search,
            contact_name,
            contact_uri,
            account,
            account_secure: false,
            account_dirty: false,
            account_cursor: 0,
            filtered_contacts: Vec::new(),
            contact_cursor: 0,
            history_cursor: 0,
            audio_field: 0,
            audio_cursors: [0; 3],
            contact_scroll: UniformListScrollHandle::new(),
            history_scroll: UniformListScrollHandle::new(),
            audio_scroll: std::array::from_fn(|_| ScrollHandle::new()),
            adding_contact: false,
            keypad_open: false,
            dtmf_digits: String::new(),
            focus_pending: false,
            quit_pending: false,
            volume_request: None,
            volume_bounds: Rc::default(),
            dispatch_error: String::new(),
            _subscriptions: subscriptions,
            _poll: poll,
        };
        this.sync_account(cx);
        this.sync_audio(cx, None);
        this.rebuild_filtered_contacts(cx);
        this.dispatch(Action::WatchOutputVolume(true), cx);
        this.focus_default(window, cx);
        this
    }

    pub fn load_settings(&mut self, store: Store, cx: &mut Context<Self>) {
        match store.load_preferences() {
            Ok(settings) => {
                cx.set_global(settings);
                self.settings_error.clear();
            }
            Err(error) => self.settings_error = format!("{error:#}"),
        }
        self.settings_store = Some(store);
        self.refresh_settings(cx);
    }

    fn refresh_settings(&self, cx: &mut Context<Self>) {
        for input in [
            &self.dial,
            &self.search,
            &self.contact_name,
            &self.contact_uri,
        ]
        .into_iter()
        .chain(self.account.iter())
        {
            input.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }

    fn change_settings(&mut self, settings: Preferences, cx: &mut Context<Self>) {
        cx.set_global(settings);
        self.settings_error = self
            .settings_store
            .as_ref()
            .and_then(|store| store.save_preferences(&settings).err())
            .map(|error| format!("{error:#}"))
            .unwrap_or_default();
        self.refresh_settings(cx);
    }

    fn settings_view(&self, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let settings = preferences(cx);
        let choice = |id: &'static str, label: &'static str, value: Preferences| {
            ui::segment(p, id, tr(cx, label), value == settings)
                .debug_selector(|| id.to_owned())
                .on_click(cx.listener(move |this, _, _, cx| this.change_settings(value, cx)))
        };
        let language = ui::segments(p, p.raised)
            .child(choice(
                "language-en",
                "English",
                Preferences {
                    language: Language::English,
                    ..settings
                },
            ))
            .child(choice(
                "language-de",
                "German",
                Preferences {
                    language: Language::German,
                    ..settings
                },
            ));
        let theme = ui::segments(p, p.raised)
            .child(choice(
                "theme-dark",
                "Dark",
                Preferences {
                    theme: Theme::Dark,
                    ..settings
                },
            ))
            .child(choice(
                "theme-light",
                "Light",
                Preferences {
                    theme: Theme::Light,
                    ..settings
                },
            ));
        // Unlike column(), no full height, so the audio lists extend the scroll area.
        page()
            .child(
                ui::settings_card(p)
                    .child(ui::setting(
                        p,
                        "setting-language",
                        tr(cx, "Language"),
                        None,
                        language,
                    ))
                    .child(ui::setting_after(
                        p,
                        "setting-theme",
                        tr(cx, "Theme"),
                        None,
                        theme,
                    )),
            )
            .child(self.audio_devices(cx))
            .into_any_element()
    }

    fn sync_account(&mut self, cx: &mut Context<Self>) {
        let a = &self.snapshot.account;
        for (input, value) in self
            .account
            .iter()
            .zip([&a.server, &a.username, &a.domain, &a.login])
        {
            input.update(cx, |input, cx| input.set_value_silent(value, cx));
        }
        self.account_secure = a.secure;
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.session.revision() == self.snapshot.revision {
            return;
        }
        let next = self.session.shared_snapshot();
        let old = std::mem::replace(&mut self.snapshot, next);
        // Older snapshots may still be published while the worker sets earlier values.
        match self.volume_request {
            Some((volume, at))
                if at.elapsed() < VOLUME_HOLD
                    && old.audio_config.output == self.snapshot.audio_config.output
                    && self.snapshot.output_volume.is_some() =>
            {
                Arc::make_mut(&mut self.snapshot).output_volume = Some(volume);
            }
            _ => self.volume_request = None,
        }
        if let Some(selected) = old.history.get(self.history_cursor) {
            self.history_cursor = self
                .snapshot
                .history
                .iter()
                .position(|entry| history_identity(entry, selected))
                .unwrap_or(0);
        }
        if !self.account_dirty && old.account != self.snapshot.account {
            self.sync_account(cx);
        }
        if old.audio_nodes != self.snapshot.audio_nodes
            || old.audio_config != self.snapshot.audio_config
        {
            self.sync_audio(cx, Some(old.as_ref()));
        }
        if old.contacts != self.snapshot.contacts {
            self.rebuild_filtered_contacts(cx);
        }
        self.contact_cursor = self
            .contact_cursor
            .min(self.filtered_contacts.len().saturating_sub(1));
        self.history_cursor = self
            .history_cursor
            .min(self.snapshot.history.len().saturating_sub(1));
        match (old.state.call_state, self.snapshot.state.call_state) {
            (CallState::Idle, CallState::Idle) => {}
            (_, CallState::Idle) => {
                self.keypad_open = false;
                self.dtmf_digits.clear();
                // Other views keep their focus, for example a contact search in progress.
                self.focus_pending = self.active == View::Phone;
            }
            // Like Android, a new call takes over the screen wherever it starts.
            (CallState::Idle, _) => {
                self.set_view(View::Phone, cx);
                self.focus_pending = true;
            }
            _ => {}
        }
        cx.notify();
    }

    fn sync_audio(&mut self, cx: &App, old: Option<&Snapshot>) {
        for field in 0..3 {
            let selected = audio_selection(&self.snapshot, field);
            let changed = old.is_none_or(|old| audio_selection(old, field) != selected);
            let options = audio_options(cx, &self.snapshot, field);
            if changed {
                self.audio_cursors[field] =
                    options.iter().position(|o| o.0 == selected).unwrap_or(0);
            } else if let Some(old) = old {
                let previous = audio_options(cx, old, field)
                    .get(self.audio_cursors[field])
                    .map(|o| o.0.clone())
                    .unwrap_or_default();
                self.audio_cursors[field] =
                    options.iter().position(|o| o.0 == previous).unwrap_or(0);
            }
        }
    }

    fn dispatch(&mut self, action: Action, cx: &mut Context<Self>) {
        self.dispatch_error = self
            .session
            .dispatch(action)
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        cx.notify();
    }

    fn rebuild_filtered_contacts(&mut self, cx: &App) {
        self.filtered_contacts =
            domain::filter_contact_indices(&self.snapshot.contacts, self.search.read(cx).value());
    }

    #[cfg(test)]
    fn contacts(&self, _cx: &App) -> Vec<Contact> {
        self.filtered_contacts
            .iter()
            .filter_map(|&i| self.snapshot.contacts.get(i).cloned())
            .collect()
    }

    /// Opens a view and moves the focus like a click on its entry in the navigation.
    pub fn change_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.set_view(view, cx);
        self.focus_default(window, cx);
    }

    /// The idle phone view is for typing a number, so its field takes focus.
    fn focus_default(&self, window: &mut Window, cx: &App) {
        if self.active == View::Phone && self.snapshot.state.call_state == CallState::Idle {
            self.focus_input(Field::Dial, window, cx);
        } else {
            window.focus(&self.focus);
        }
    }

    fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        // The volume control sits on the phone view and polls only while it is shown.
        if (self.active == View::Phone) != (view == View::Phone) {
            self.dispatch(Action::WatchOutputVolume(view == View::Phone), cx);
        }
        if view == View::Settings && self.active != View::Settings {
            self.dispatch(Action::RefreshAudio, cx);
        }
        self.active = view;
        if view == View::Account {
            self.account_cursor = 0;
        }
        cx.notify();
    }

    fn send_digit(&mut self, digit: char, cx: &mut Context<Self>) {
        self.dtmf_digits.push(digit);
        if let Some((cut, _)) = self.dtmf_digits.char_indices().rev().nth(MAX_DTMF_DISPLAY) {
            self.dtmf_digits.drain(..=cut);
        }
        self.dispatch(Action::SendDigit(digit), cx);
    }

    fn typing(&self, window: &Window, cx: &App) -> bool {
        [
            &self.dial,
            &self.search,
            &self.contact_name,
            &self.contact_uri,
        ]
        .into_iter()
        .chain(self.account.iter())
        .any(|input| input.focus_handle(cx).is_focused(window))
    }

    fn focus_input(&self, field: Field, window: &mut Window, cx: &App) {
        let entity = match field {
            Field::Dial => &self.dial,
            Field::Search => &self.search,
            Field::ContactName => &self.contact_name,
            Field::ContactUri => &self.contact_uri,
            Field::Account(i) => &self.account[i],
        };
        window.focus(&entity.focus_handle(cx));
    }

    fn input_event(
        &mut self,
        field: Field,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Changed => {
                if matches!(field, Field::Account(_)) {
                    self.account_dirty = true;
                }
                if field == Field::Search {
                    self.contact_cursor = 0;
                    self.rebuild_filtered_contacts(cx);
                }
            }
            InputEvent::Escape => {
                window.focus(&self.focus);
                if matches!(field, Field::ContactName | Field::ContactUri) {
                    self.adding_contact = false;
                }
            }
            InputEvent::Submit | InputEvent::Next | InputEvent::Previous => {
                let submit = matches!(event, InputEvent::Submit);
                match field {
                    Field::Dial => {
                        window.focus(&self.focus);
                        if submit {
                            self.dial_number(cx);
                        }
                    }
                    Field::Search => window.focus(&self.focus),
                    Field::ContactName => self.focus_input(Field::ContactUri, window, cx),
                    Field::ContactUri if submit => self.save_contact(window, cx),
                    Field::ContactUri => self.focus_input(Field::ContactName, window, cx),
                    Field::Account(i) => {
                        self.account_cursor = if matches!(event, InputEvent::Previous) {
                            (i + 6) % 7
                        } else {
                            i + 1
                        };
                        if self.account_cursor < 5 {
                            self.focus_input(Field::Account(self.account_cursor), window, cx);
                        } else {
                            window.focus(&self.focus);
                        }
                    }
                }
            }
        }
        cx.notify();
    }

    fn dial_number(&mut self, cx: &mut Context<Self>) {
        let target = self.dial.read(cx).value().trim().to_owned();
        if !target.is_empty() {
            self.dispatch(Action::Dial(target), cx);
        }
    }

    fn begin_contact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.adding_contact = true;
        self.contact_name
            .update(cx, |input, cx| input.set_value("", cx));
        self.contact_uri
            .update(cx, |input, cx| input.set_value("", cx));
        self.focus_input(Field::ContactName, window, cx);
        cx.notify();
    }

    fn save_contact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let uri = self.contact_uri.read(cx).value().trim().to_owned();
        if uri.is_empty() {
            return;
        }
        let name = self.contact_name.read(cx).value().trim().to_owned();
        self.dispatch(Action::AddContact(Contact { name, uri }), cx);
        self.adding_contact = false;
        window.focus(&self.focus);
    }

    fn save_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let [server, username, domain, login, password] =
            std::array::from_fn(|i| self.account[i].read(cx).value().to_owned());
        self.account[4].update(cx, |input, cx| input.set_value_silent("", cx));
        self.account_dirty = false;
        window.focus(&self.focus);
        self.dispatch(
            Action::SaveAccount(AccountCredentials {
                server: server.trim().into(),
                username: username.trim().into(),
                domain: domain.trim().into(),
                login: login.trim().into(),
                password,
                secure: Some(self.account_secure),
            }),
            cx,
        );
    }

    /// Ctrl+1 to Ctrl+5, Ctrl+(Shift+)Tab, F1 and Ctrl+F switch views, also from text fields.
    /// Typing on the idle phone view goes to the dial field, even after Esc left it.
    /// During a call, typed digits go to an open keypad.
    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.quit_pending {
            return;
        }
        if let Some(view) = self.view_shortcut(&event.keystroke) {
            cx.stop_propagation();
            self.change_view(view, window, cx);
            return;
        }
        if event.keystroke.key == "f" && event.keystroke.modifiers == Modifiers::control() {
            cx.stop_propagation();
            self.search_contacts(window, cx);
            return;
        }
        if self.active != View::Phone || self.typing(window, cx) {
            return;
        }
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
            return;
        }
        let Some(text) = keystroke.key_char.as_deref() else {
            return;
        };
        if text.chars().any(char::is_control) {
            return;
        }
        let state = &self.snapshot.state;
        match state.call_state {
            CallState::Idle => {
                self.focus_input(Field::Dial, window, cx);
                self.dial.update(cx, |input, cx| input.insert(text, cx));
            }
            // An open keypad takes typed digits as DTMF, like clicking its keys.
            CallState::Active if self.keypad_open && !state.on_hold => {
                let mut chars = text.chars();
                if let (Some(digit), None) = (chars.next(), chars.next())
                    && domain::is_dtmf_digit(digit)
                {
                    self.send_digit(digit, cx);
                }
            }
            _ => {}
        }
    }

    /// Cancels an open contact form, because the search sits in the list.
    fn search_contacts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.adding_contact = false;
        self.set_view(View::Contacts, cx);
        self.focus_input(Field::Search, window, cx);
    }

    fn view_shortcut(&self, keystroke: &Keystroke) -> Option<View> {
        let modifiers = &keystroke.modifiers;
        if keystroke.key == "f1" && !modifiers.modified() {
            return Some(View::Help);
        }
        if !modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
            return None;
        }
        let count = View::ALL.len();
        // From Help, Ctrl+Tab wraps around as if Help came after Settings.
        let current = View::ALL.iter().position(|view| *view == self.active);
        match keystroke.key.as_str() {
            "tab" if modifiers.shift => {
                Some(View::ALL[current.map_or(count - 1, |i| (i + count - 1) % count)])
            }
            "tab" => Some(View::ALL[current.map_or(0, |i| (i + 1) % count)]),
            _ if modifiers.shift => None,
            key => key
                .parse::<usize>()
                .ok()
                .and_then(|number| View::ALL.get(number.checked_sub(1)?).copied()),
        }
    }

    fn compact_header(&self, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        div()
            .debug_selector(|| "sippy-compact-header".into())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(8.))
            .px(px(PAD))
            .py(px(8.))
            .child(ui::icon(icons::PHONE, 18., p.accent))
            .child(
                div()
                    .debug_selector(|| "sippy-name".into())
                    .type_(type_::LG)
                    .text_color(p.text)
                    .child("Sippy"),
            )
            .into_any_element()
    }

    fn navigation(&self, compact: bool, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let navigation = div().flex().gap(px(4.)).flex_shrink_0();
        let navigation = if compact {
            navigation
                .flex_row()
                .flex_wrap()
                .gap(px(2.))
                .px(px(8.))
                .pb(px(8.))
        } else {
            navigation
                .flex_col()
                .w(px(NAV_W))
                .h_full()
                .p(px(GAP))
                .child(
                    div()
                        .debug_selector(|| "sippy-brand".into())
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(10.))
                        .child(ui::icon(icons::PHONE, 18., p.accent))
                        .child(
                            div()
                                .debug_selector(|| "sippy-name".into())
                                .type_(type_::LG)
                                .text_color(p.text)
                                .child("Sippy"),
                        ),
                )
        };
        navigation
            .children(View::ALL.iter().enumerate().map(|(i, view)| {
                let view = *view;
                ui::nav_item(
                    p,
                    ("view", i),
                    view.icon(),
                    tr(cx, view.name()),
                    self.active == view,
                )
                .debug_selector(|| format!("view-{i}"))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.change_view(view, window, cx)),
                )
            }))
            .when(!compact, |navigation| navigation.child(div().flex_1()))
            .child(
                // Compact: the icon alone, at the right end of the row.
                ui::nav_item(
                    p,
                    "view-help",
                    View::Help.icon(),
                    if compact { "" } else { tr(cx, "Help") },
                    self.active == View::Help,
                )
                .debug_selector(|| "view-help".into())
                .when(compact, |item| item.ml_auto())
                .on_click(
                    cx.listener(|this, _, window, cx| this.change_view(View::Help, window, cx)),
                ),
            )
            .into_any_element()
    }

    fn help_view(&self, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        page()
            .children(SHORTCUTS.iter().map(|(title, rows)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(ui::section_title(p, tr(cx, title)))
                    .child(ui::settings_card(p).children(rows.iter().enumerate().map(
                        |(i, (keys, description))| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(GAP))
                                .min_h(px(44.))
                                .py(px(8.))
                                .when(i > 0, |row| row.border_t_1().border_color(p.line))
                                .child(
                                    div()
                                        .w(px(176.))
                                        .flex_shrink_0()
                                        .flex()
                                        .child(ui::tag(p, tr(cx, keys))),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .type_(type_::SM)
                                        .text_color(p.muted)
                                        .child(tr(cx, description)),
                                )
                        },
                    )))
            }))
            .into_any_element()
    }

    fn phone(&self, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let state = &self.snapshot.state;
        if state.call_state != CallState::Idle {
            return self.call_screen(cx);
        }
        let dnd = self.toggle(
            "dnd",
            icons::BELL_OFF,
            "DND",
            state.dnd,
            true,
            |this, cx| this.dispatch(Action::ToggleDnd, cx),
            cx,
        );
        let call = round(p, "dial", 64., Round::Primary, icons::PHONE, 28.).on_click(cx.listener(
            |this, _, window, cx| {
                if this.dial.read(cx).value().trim().is_empty() {
                    this.focus_input(Field::Dial, window, cx);
                } else {
                    window.focus(&this.focus);
                    this.dial_number(cx);
                }
            },
        ));
        let backspace = round(p, "dial-backspace", 56., Round::Ghost, icons::DELETE, 24.).on_click(
            cx.listener(|this, _, window, cx| {
                this.focus_input(Field::Dial, window, cx);
                this.dial.update(cx, |input, cx| input.delete_backward(cx));
            }),
        );
        // The footer shows the registration status. Only a failure has a reason worth reading.
        let failed = state.registration == RegistrationState::Failed;
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .gap_6()
            .size_full()
            .min_h(px(420.))
            .pt_4()
            .pb_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(GAP))
                    .w_full()
                    .when(failed, |top| {
                        top.child(
                            ui::pill(
                                p,
                                registration_tone(&self.snapshot),
                                p.raised,
                                registration_text(cx, &self.snapshot),
                            )
                            .max_w_full(),
                        )
                    })
                    .child(
                        div()
                            .debug_selector(|| "input-Dial".into())
                            // A fixed width; with w_full and max_w the field took the
                            // whole pane width once the volume row joined the view.
                            .w(px(PHONE_COLUMN_WIDTH))
                            .max_w_full()
                            .child(self.dial.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_8()
                    .child(keypad_grid("dialpad", cx, |this, digit, window, cx| {
                        this.focus_input(Field::Dial, window, cx);
                        this.dial
                            .update(cx, |input, cx| input.insert(&digit.to_string(), cx));
                    }))
                    // DND and backspace flank the call button like Android's dialer.
                    // Equal slots keep the call button centred although only DND has a label.
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_4()
                            .child(div().flex().justify_center().w(px(88.)).child(dnd))
                            .child(call)
                            .child(div().flex().justify_center().w(px(88.)).child(backspace)),
                    )
                    .child(self.volume_control(cx)),
            )
            .into_any_element()
    }

    fn call_screen(&self, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let state = &self.snapshot.state;
        let name = display_peer(cx, &state.peer);
        let address = domain::peer_display(&state.call_target);
        let (status, tone) = call_status(cx, &self.snapshot);
        let caller = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(GAP))
            .w_full()
            .child(ui::pill(p, tone, p.raised, status))
            .child(avatar(p, &name))
            .child(
                div()
                    .max_w_full()
                    .truncate()
                    .type_(type_::XXL)
                    .child(name.clone()),
            )
            .when(!address.is_empty() && address != name, |caller| {
                caller.child(
                    div()
                        .max_w_full()
                        .truncate()
                        .type_(type_::SM)
                        .text_color(p.muted)
                        .child(address),
                )
            });
        let middle = match state.call_state {
            CallState::Active if self.keypad_open => self.keypad(cx),
            CallState::Active => self.call_controls(cx),
            _ => div().into_any_element(),
        };
        let hangup = labeled(
            cx,
            round(p, "hangup", 64., Round::Danger, icons::PHONE_OFF, 28.)
                .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::Hangup, cx))),
            "",
        );
        let actions = div().flex().justify_center().gap(px(96.));
        let actions = match state.call_state {
            CallState::Incoming => actions
                .child(labeled(
                    cx,
                    round(p, "reject", 64., Round::Danger, icons::PHONE_OFF, 28.)
                        .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::Reject, cx))),
                    "Decline",
                ))
                .child(labeled(
                    cx,
                    round(p, "answer", 64., Round::Primary, icons::PHONE, 28.)
                        .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::Answer, cx))),
                    "Answer",
                )),
            // The hide button sits right of hang-up; a same-sized spacer keeps hang-up centred.
            CallState::Active if self.keypad_open => actions
                .gap(px(32.))
                .child(div().size(px(56.)))
                .child(hangup)
                .child(
                    round(p, "keypad-hide", 56., Round::Key, icons::CHEVRON_DOWN, 24.).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.keypad_open = false;
                            cx.notify();
                        }),
                    ),
                ),
            _ => actions.child(hangup),
        };
        div()
            .id("call-screen")
            .debug_selector(|| "call-screen".into())
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .gap_6()
            .size_full()
            .min_h(px(420.))
            .pt_4()
            .pb_4()
            .child(caller)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_8()
                    .child(middle)
                    .child(actions)
                    .child(self.volume_control(cx)),
            )
            .into_any_element()
    }

    fn call_controls(&self, cx: &Context<Self>) -> AnyElement {
        let state = &self.snapshot.state;
        let hold = state.on_hold;
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap_6()
            .child(self.toggle(
                "mute",
                icons::MIC_OFF,
                "Mute",
                state.muted,
                !hold,
                |this, cx| this.dispatch(Action::ToggleMute, cx),
                cx,
            ))
            .child(self.toggle(
                "keypad",
                icons::GRIP,
                "Keypad",
                false,
                !hold,
                |this, cx| {
                    this.keypad_open = true;
                    cx.notify();
                },
                cx,
            ))
            .child(self.toggle(
                "hold",
                icons::PAUSE,
                "Hold",
                hold,
                true,
                |this, cx| this.dispatch(Action::ToggleHold, cx),
                cx,
            ))
            .child(self.toggle(
                "dnd",
                icons::BELL_OFF,
                "DND",
                state.dnd,
                true,
                |this, cx| this.dispatch(Action::ToggleDnd, cx),
                cx,
            ))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn toggle(
        &self,
        id: &'static str,
        glyph: &'static str,
        label: &'static str,
        active: bool,
        enabled: bool,
        handler: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> Div {
        let kind = if active { Round::Active } else { Round::Key };
        let button = round_with(palette(cx), id, 56., kind, glyph, 24., enabled);
        let button = if enabled {
            button.on_click(cx.listener(move |this, _, _, cx| handler(this, cx)))
        } else {
            button
        };
        labeled(cx, button, label)
    }

    fn keypad(&self, cx: &Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .child(
                div()
                    .debug_selector(|| "dtmf-digits".into())
                    .h(px(36.))
                    .type_(type_::XXL)
                    .child(self.dtmf_digits.clone()),
            )
            .child(keypad_grid("dtmf", cx, |this, digit, _, cx| {
                this.send_digit(digit, cx)
            }))
            .into_any_element()
    }

    fn call_banner(&self, cx: &Context<Self>) -> AnyElement {
        let (status, tone) = call_status(cx, &self.snapshot);
        ui::banner(
            palette(cx),
            tone,
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(div().flex_shrink_0().child(status))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(display_peer(cx, &self.snapshot.state.peer)),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .type_(type_::SM_MEDIUM)
                        .child(tr(cx, "Return to call")),
                ),
        )
        .id("call-banner")
        .debug_selector(|| "call-banner".into())
        .mb(px(GAP))
        .cursor_pointer()
        .hover(|style| style.opacity(0.85))
        .on_click(cx.listener(|this, _, window, cx| this.change_view(View::Phone, window, cx)))
        .into_any_element()
    }

    fn contacts_view(&self, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        if self.adding_contact {
            return column()
                .child(ui::section_title(p, tr(cx, "Add contact")))
                .child(
                    ui::card(p)
                        .child(input_row(cx, "Name", self.contact_name.clone()))
                        .child(input_row(cx, "SIP address", self.contact_uri.clone())),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            button(
                                cx,
                                "save-contact",
                                None,
                                tr(cx, "Save contact"),
                                BtnKind::Primary,
                                p.card,
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.save_contact(window, cx)),
                            ),
                        )
                        .child(
                            button(
                                cx,
                                "cancel-contact",
                                None,
                                tr(cx, "Cancel"),
                                BtnKind::Normal,
                                p.card,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.adding_contact = false;
                                    window.focus(&this.focus);
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .into_any_element();
        }
        let count = self.filtered_contacts.len();
        let empty = count == 0;
        let mut pane = column().child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .debug_selector(|| "input-Search".into())
                        .flex_1()
                        .min_w_0()
                        .child(self.search.clone()),
                )
                .child(
                    button(
                        cx,
                        "add-contact",
                        Some(icons::PLUS),
                        tr(cx, "Add"),
                        BtnKind::Primary,
                        p.card,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.begin_contact(window, cx))),
                ),
        );
        if empty {
            pane = pane.child(ui::empty(p, tr(cx, "No matching contacts.")));
        }
        pane.child(
            uniform_list(
                "contact-list",
                count,
                cx.processor(|this, range: Range<usize>, _window, cx| {
                    let p = palette(cx);
                    range
                        .filter_map(|i| {
                            let &index = this.filtered_contacts.get(i)?;
                            let contact = this.snapshot.contacts.get(index)?;
                            let named = !contact.name.trim().is_empty();
                            let name = if named {
                                domain::clamp_text(&contact.name, MAX_CONTACT_NAME)
                            } else {
                                domain::clamp_text(&contact.uri, MAX_FIELD_LENGTH)
                            };
                            let uri = domain::clamp_text(&contact.uri, MAX_FIELD_LENGTH);
                            let dial_uri = contact.uri.clone();
                            let remove_uri = contact.uri.clone();
                            Some(
                                row(p, ("contact", i), this.contact_cursor == i)
                                    .w_full()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(div().truncate().child(name))
                                            .when(named, |text| {
                                                text.child(
                                                    div()
                                                        .truncate()
                                                        .type_(type_::XS)
                                                        .text_color(p.muted)
                                                        .child(uri),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_shrink_0()
                                            .items_center()
                                            .child(
                                                icon_button(
                                                    p,
                                                    ("contact-dial", i),
                                                    || format!("contact-dial-{i}"),
                                                    icons::PHONE,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.dispatch(
                                                        Action::Dial(dial_uri.clone()),
                                                        cx,
                                                    )
                                                })),
                                            )
                                            .child(
                                                icon_button(
                                                    p,
                                                    ("contact-remove", i),
                                                    || format!("contact-remove-{i}"),
                                                    icons::TRASH,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.dispatch(
                                                        Action::RemoveContact(remove_uri.clone()),
                                                        cx,
                                                    )
                                                })),
                                            ),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.contact_cursor = i;
                                        window.focus(&this.focus);
                                        cx.notify();
                                    })),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .flex_1()
            .min_h_0()
            .track_scroll(self.contact_scroll.clone()),
        )
        .into_any_element()
    }

    fn audio_devices(&self, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let mut pane = div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(ui::section_title(p, tr(cx, "Audio")));
        if self.snapshot.ringtone_restart_required {
            pane = pane.child(ui::banner(
                p,
                Tone::Warn,
                tr(cx, "Restart Sippy to ring on the selected ringtone output."),
            ));
        }
        for (field, title) in ["Output", "Input", "Ringtone"].into_iter().enumerate() {
            let selected = audio_selection(&self.snapshot, field);
            pane = pane.child(
                ui::card(p)
                    .max_h(px(200.))
                    .gap(px(8.))
                    .child(
                        ui::label(p, tr(cx, title)).when(field == self.audio_field, |label| {
                            label.text_color(p.accent)
                        }),
                    )
                    .child(
                        div()
                            .id(("audio-list", field))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.audio_scroll[field])
                            .children(
                                audio_options(cx, &self.snapshot, field)
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, (name, label))| {
                                        row(
                                            p,
                                            ("audio-option", field * 10000 + i),
                                            self.audio_field == field
                                                && self.audio_cursors[field] == i,
                                        )
                                        .h(px(36.))
                                        .child(
                                            div()
                                                .size(px(16.))
                                                .flex_none()
                                                .children((name == selected).then(|| {
                                                    ui::icon(icons::CHECK, 16., p.accent)
                                                })),
                                        )
                                        .child(div().flex_1().min_w_0().truncate().child(label))
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.audio_field = field;
                                                this.audio_cursors[field] = i;
                                                window.focus(&this.focus);
                                                this.dispatch(
                                                    Action::SetAudio {
                                                        field: audio_field(field),
                                                        name: name.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        )
                                    }),
                            ),
                    ),
            );
        }
        pane.into_any_element()
    }

    fn volume_control(&self, cx: &Context<Self>) -> impl IntoElement {
        let fraction = self
            .snapshot
            .output_volume
            .map_or(0.0, |v| v.clamp(0.0, 1.0));
        let value = if let Some(volume) = self.snapshot.output_volume {
            format!("{}%", (volume * 100.0).round() as i32)
        } else {
            tr(cx, "Unavailable").to_owned()
        };
        let p = palette(cx);
        let bounds = self.volume_bounds.clone();
        // The label matches the button captions. Slider and value span the dial field's width.
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .w(px(PHONE_COLUMN_WIDTH))
            .max_w_full()
            .child(
                div()
                    .type_(type_::SM)
                    .text_color(p.muted)
                    .child(tr(cx, "Output volume")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .w_full()
                    .child(
                        // The margin keeps the knob inside the column at 0 and 100 %.
                        div()
                            .id("volume-slider")
                            .debug_selector(|| "volume-slider".into())
                            .relative()
                            .flex()
                            .items_center()
                            .flex_1()
                            .min_w_0()
                            .mx(px(VOLUME_KNOB / 2.))
                            .h(px(VOLUME_KNOB + 4.))
                            .cursor_pointer()
                            .child(
                                canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                                    .absolute()
                                    .size_full(),
                            )
                            .child(
                                // Fuge bars are neutral: a track in `track` and a fill in the
                                // text color, up to the current level.
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(6.))
                                    .rounded_full()
                                    .bg(p.track)
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .w(relative(fraction))
                                            .h_full()
                                            .rounded_full()
                                            .bg(p.text),
                                    ),
                            )
                            .when(self.snapshot.output_volume.is_some(), |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .left(relative(fraction))
                                        .ml(px(-VOLUME_KNOB / 2.))
                                        .size(px(VOLUME_KNOB))
                                        .rounded_full()
                                        .bg(p.text)
                                        .border_2()
                                        .border_color(p.bg),
                                )
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                                    window.focus(&this.focus);
                                    let bounds = this.volume_bounds.get();
                                    this.set_volume_steps(
                                        slider_steps(bounds, event.position.x),
                                        cx,
                                    );
                                }),
                            )
                            .on_drag(VolumeDrag, |_, _, _, cx| cx.new(|_| VolumeDrag))
                            .on_drag_move(cx.listener(
                                |this, event: &gpui::DragMoveEvent<VolumeDrag>, _, cx| {
                                    let steps = slider_steps(event.bounds, event.event.position.x);
                                    // Dragging within one step must not spawn another wpctl call.
                                    if this.snapshot.output_volume.map(volume_steps) != Some(steps)
                                    {
                                        this.set_volume_steps(steps, cx);
                                    }
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .type_(type_::SM)
                            .text_color(p.muted)
                            .child(value),
                    ),
            )
    }

    fn set_volume_steps(&mut self, steps: i32, cx: &mut Context<Self>) {
        if self.snapshot.output_volume.is_none() {
            return;
        }
        let volume = steps.clamp(0, VOLUME_STEPS) as f32 / VOLUME_STEPS as f32;
        // Snapshots arrive asynchronously; repeated inputs must step from the chosen value.
        Arc::make_mut(&mut self.snapshot).output_volume = Some(volume);
        self.dispatch(Action::SetOutputVolume(volume), cx);
        self.volume_request = self
            .dispatch_error
            .is_empty()
            .then(|| (volume, Instant::now()));
    }

    fn account_view(&self, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let mut fields = ui::card(p);
        for (i, label) in ["Server", "User", "Domain", "Login", "Password"]
            .into_iter()
            .enumerate()
        {
            fields = fields.child(input_row(cx, label, self.account[i].clone()));
        }
        // A keyboard cursor on the switch or the button shows as the accent frame.
        let secure = ui::settings_card(p)
            .when(self.account_cursor == 5, |card| card.border_color(p.accent))
            .child(
                ui::setting(
                    p,
                    "secure",
                    tr(cx, "TLS and SRTP"),
                    None,
                    ui::switch(p, self.account_secure),
                )
                .debug_selector(|| "secure".into())
                .cursor_pointer()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.account_cursor = 5;
                    this.account_secure = !this.account_secure;
                    this.account_dirty = true;
                    window.focus(&this.focus);
                    cx.notify();
                })),
            );
        let save = button(
            cx,
            "save-account",
            None,
            tr(cx, "Save account"),
            BtnKind::Primary,
            p.card,
        )
        .when(self.account_cursor == 6, |save| save.border_color(p.accent))
        .on_click(cx.listener(|this, _, window, cx| this.save_account(window, cx)));
        page()
            .child(fields)
            .child(secure)
            .child(div().flex().child(save))
            .into_any_element()
    }

    fn history(&self, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let mut pane = column();
        if self.snapshot.history.is_empty() {
            pane = pane.child(ui::empty(p, tr(cx, "No calls yet.")));
        }
        if let Some(call) = self.snapshot.history.get(self.history_cursor) {
            let target = call.target.clone();
            pane = pane.child(
                div().flex().child(
                    button(
                        cx,
                        "redial",
                        Some(icons::PHONE),
                        tr(cx, "Dial"),
                        BtnKind::Primary,
                        p.card,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch(Action::Dial(target.clone()), cx)
                    })),
                ),
            );
        }
        let count = self.snapshot.history.len();
        pane.child(
            uniform_list(
                "history-list",
                count,
                cx.processor(|this, range: Range<usize>, _window, cx| {
                    let p = palette(cx);
                    range
                        .filter_map(|i| {
                            let call = this.snapshot.history.get(i)?;
                            let target = call.target.clone();
                            let peer = if call.peer.is_empty() {
                                &call.target
                            } else {
                                &call.peer
                            };
                            let missed = call.outcome == CallOutcome::Missed;
                            let (glyph, glyph_color) = match (missed, call.direction) {
                                (true, _) => (icons::PHONE_MISSED, p.bad),
                                (_, CallDirection::Incoming) => (icons::PHONE_INCOMING, p.muted),
                                _ => (icons::PHONE_OUTGOING, p.muted),
                            };
                            Some(
                                row(p, ("history", i), this.history_cursor == i)
                                    .w_full()
                                    .child(ui::icon(glyph, 16., glyph_color))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(div().truncate().child(domain::clamp_text(
                                                peer,
                                                domain::MAX_PEER_DISPLAY_LENGTH,
                                            )))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .type_(type_::XS)
                                                    .text_color(p.muted)
                                                    .child(history_time(
                                                        cx,
                                                        call.ended_at,
                                                        this.snapshot.now,
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_color(if missed { p.bad } else { p.muted })
                                            .child(history_result(cx, call)),
                                    )
                                    .child(
                                        icon_button(
                                            p,
                                            ("history-dial", i),
                                            || format!("history-dial-{i}"),
                                            icons::PHONE,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.dispatch(Action::Dial(target.clone()), cx)
                                            }),
                                        ),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.history_cursor = i;
                                        window.focus(&this.focus);
                                        cx.notify();
                                    })),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .flex_1()
            .min_h_0()
            .track_scroll(self.history_scroll.clone()),
        )
        .into_any_element()
    }

    fn footer(&self, compact: bool, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let state = &self.snapshot.state;
        let mut error = if !self.settings_error.is_empty() {
            format!("{}: {}", tr(cx, "Settings"), self.settings_error)
        } else if self.dispatch_error.is_empty() {
            self.snapshot.last_error.clone()
        } else {
            self.dispatch_error.clone()
        };
        let password = self.account[4].read(cx).value();
        if !password.is_empty() {
            error = error.replace(password, "••••");
        }
        let tone = registration_tone(&self.snapshot);
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(8.))
            .px(px(PAD))
            .py(px(8.))
            .border_t_1()
            .border_color(p.line)
            .type_(type_::SM)
            .text_color(p.muted)
            .when(!error.is_empty(), |footer| {
                footer.child(ui::banner(
                    p,
                    Tone::Bad,
                    format!(
                        "{}: {}",
                        tr(cx, "Error"),
                        domain::clamp_text(&error, domain::MAX_COMMAND_ERROR)
                    ),
                ))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(6.))
                            .child(ui::dot(match tone {
                                Tone::Ok => p.ok,
                                Tone::Bad => p.bad,
                                _ => p.warn_dot,
                            }))
                            .child(tr(cx, short_registration(&self.snapshot))),
                    )
                    .when(
                        !compact && !self.snapshot.account.username.is_empty(),
                        |bar| {
                            bar.child(div().max_w(px(120.)).truncate().child(domain::clamp_text(
                                &self.snapshot.account.username,
                                MAX_FIELD_LENGTH,
                            )))
                        },
                    )
                    .child(div().flex_1())
                    .when(
                        state.call_state == CallState::Active && state.muted,
                        |bar| bar.child(ui::pill(p, Tone::Neutral, p.raised, tr(cx, "Muted"))),
                    )
                    .when(state.dnd, |bar| {
                        bar.child(ui::pill(p, Tone::Accent, p.raised, tr(cx, "DND on")))
                    }),
            )
            .into_any_element()
    }
}

impl Focusable for Workspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // refresh has no window, so focus follows call start and end here.
        if std::mem::take(&mut self.focus_pending) {
            self.focus_default(window, cx);
        }
        let compact = window.viewport_size().width < px(760.);
        let banner = (self.snapshot.state.call_state != CallState::Idle
            && self.active != View::Phone)
            .then(|| self.call_banner(cx));
        let body = match self.active {
            View::Phone => self.phone(cx),
            View::Contacts => self.contacts_view(cx),
            View::Account => self.account_view(cx),
            View::History => self.history(cx),
            View::Settings => self.settings_view(cx),
            View::Help => self.help_view(cx),
        };
        let p = palette(cx);
        div()
            .id("workspace")
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .bg(p.bg)
            .text_color(p.text)
            .font_family(fuge::FAMILY)
            .type_(type_::MD)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .when(compact, |root| {
                root.child(self.compact_header(cx))
                    .child(self.navigation(true, cx))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .when(!compact, |main| main.child(self.navigation(false, cx)))
                    .child(
                        div()
                            .id("active-pane")
                            .flex_1()
                            .min_w_0()
                            .p(px(if compact { PAD } else { PANE_PAD }))
                            .overflow_y_scroll()
                            .children(banner)
                            .child(body),
                    ),
            )
            .child(self.footer(compact, cx))
            .when(self.quit_pending, |root| {
                root.child(
                    ui::modal_backdrop(p).child(
                        ui::modal(p)
                            .child(tr(cx, "A call is in progress. Quit anyway?"))
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .gap_2()
                                    .child(
                                        button(
                                            cx,
                                            "cancel-quit",
                                            None,
                                            tr(cx, "Stay"),
                                            BtnKind::Primary,
                                            p.raised,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.quit_pending = false;
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        button(
                                            cx,
                                            "confirm-quit",
                                            None,
                                            tr(cx, "Quit"),
                                            BtnKind::Danger,
                                            p.raised,
                                        )
                                        .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                                    ),
                            ),
                    ),
                )
            })
    }
}

/// Blocks of a view one below the other. It fills the height, so lists can scroll inside.
fn column() -> Div {
    page().h_full()
}
/// Like `column`, but as tall as its content, so the pane scrolls instead.
fn page() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .w_full()
        .max_w(px(720.))
}
/// Labeled input of a view. The wrapper carries the selector `input-<label>`.
fn input_row(cx: &App, label: &'static str, input: Entity<TextInput>) -> Div {
    ui::field(
        palette(cx),
        tr(cx, label),
        div()
            .debug_selector(|| format!("input-{label}"))
            .w_full()
            .child(input),
        None,
    )
}

/// Look of a round button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Round {
    /// Surface in `card`, for keys and switches.
    Key,
    /// The one main action: text color as surface.
    Primary,
    /// Hang up and decline.
    Danger,
    /// A switch that is on.
    Active,
    /// No surface until hover.
    Ghost,
}
fn round(
    p: &Palette,
    id: impl Into<SharedString>,
    size: f32,
    kind: Round,
    glyph: &'static str,
    glyph_size: f32,
) -> Stateful<Div> {
    round_with(p, id, size, kind, glyph, glyph_size, true)
}
fn round_with(
    p: &Palette,
    id: impl Into<SharedString>,
    size: f32,
    kind: Round,
    glyph: &'static str,
    glyph_size: f32,
    enabled: bool,
) -> Stateful<Div> {
    round_base(p, id, size, kind, enabled).child(ui::icon(
        glyph,
        glyph_size,
        round_colors(p, kind).1,
    ))
}
/// Surface and foreground of a round button.
fn round_colors(p: &Palette, kind: Round) -> (Hsla, Hsla) {
    match kind {
        Round::Key => (p.card, p.text),
        Round::Primary => (p.text, p.bg),
        Round::Danger => (p.bad, p.bg),
        Round::Active => (p.accent_soft, p.accent),
        Round::Ghost => (Hsla::transparent_black(), p.muted),
    }
}
/// A circle for the caller to fill: digit keys put text in it.
fn round_base(
    p: &Palette,
    id: impl Into<SharedString>,
    size: f32,
    kind: Round,
    enabled: bool,
) -> Stateful<Div> {
    let (bg, fg) = round_colors(p, kind);
    let hover = match kind {
        Round::Primary => p.text_press,
        Round::Ghost => p.press,
        _ => bg.blend(p.press),
    };
    let id: SharedString = id.into();
    let selector = id.clone();
    let circle = div()
        .id(id)
        .debug_selector(move || selector.to_string())
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded_full()
        .bg(bg)
        .text_color(fg);
    if enabled {
        circle.cursor_pointer().hover(move |style| style.bg(hover))
    } else {
        circle.opacity(0.55)
    }
}
fn keypad_grid(
    prefix: &'static str,
    cx: &Context<Workspace>,
    press: fn(&mut Workspace, char, &mut Window, &mut Context<Workspace>),
) -> Div {
    let p = palette(cx);
    div()
        .grid()
        .grid_cols(3)
        .gap(px(GAP))
        .children(KEYPAD.iter().map(|&(digit, letters)| {
            round_base(p, format!("{prefix}-{digit}"), 56., Round::Key, true)
                .flex_col()
                .gap_0()
                .child(
                    div()
                        .type_(type_::XL)
                        .line_height(relative(1.1))
                        .child(digit.to_string()),
                )
                .when(!letters.is_empty(), |key| {
                    key.child(
                        div()
                            .type_(type_::XS)
                            .line_height(relative(1.))
                            .text_color(p.muted)
                            .child(letters),
                    )
                })
                .on_click(cx.listener(move |this, _, window, cx| press(this, digit, window, cx)))
        }))
}
fn icon_button(
    p: &Palette,
    id: impl Into<ElementId>,
    selector: impl FnOnce() -> String,
    glyph: &'static str,
) -> Stateful<Div> {
    ui::icon_btn(p, id, glyph, true).debug_selector(selector)
}
fn labeled(cx: &App, button: impl IntoElement, label: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .child(button)
        .when(!label.is_empty(), |column| {
            column.child(
                div()
                    .type_(type_::SM)
                    .text_color(palette(cx).muted)
                    .child(tr(cx, label)),
            )
        })
}
fn avatar(p: &Palette, name: &str) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(96.))
        .rounded_full()
        .bg(p.raised)
        .type_(type_::XXL)
        .text_color(p.text)
        .child(initials(name))
}
/// First letters of the first two words that start with a letter, so "Alice (203)" gives "A".
fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|word| word.chars().next().filter(|first| first.is_alphabetic()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}
fn call_status(cx: &App, snapshot: &Snapshot) -> (String, Tone) {
    let state = &snapshot.state;
    match state.call_state {
        CallState::Incoming => (tr(cx, "Incoming call").into(), Tone::Accent),
        CallState::Outgoing => (tr(cx, "Calling…").into(), Tone::Accent),
        CallState::Active if state.on_hold => (tr(cx, "On hold").into(), Tone::Warn),
        CallState::Active => (duration(state.call_started_at, snapshot.now), Tone::Ok),
        CallState::Idle => (String::new(), Tone::Neutral),
    }
}
fn button(
    cx: &App,
    id: &'static str,
    glyph: Option<&'static str>,
    label: &str,
    kind: BtnKind,
    lift: Hsla,
) -> Stateful<Div> {
    ui::btn(palette(cx), id, glyph, label, kind, lift, true).debug_selector(|| id.to_owned())
}
fn row(p: &Palette, id: (&'static str, usize), selected: bool) -> Stateful<Div> {
    ui::list_row(p, id)
        .debug_selector(|| format!("{}-{}", id.0, id.1))
        .when(selected, |row| row.bg(p.accent_soft))
}
fn volume_steps(volume: f32) -> i32 {
    (volume.clamp(0.0, 1.0) * VOLUME_STEPS as f32).round() as i32
}
fn slider_steps(bounds: Bounds<Pixels>, x: Pixels) -> i32 {
    let width = f32::from(bounds.size.width);
    if width <= 0. {
        return 0;
    }
    volume_steps(f32::from(x - bounds.origin.x) / width)
}

/// Drag payload of the volume slider; it renders nothing under the cursor.
struct VolumeDrag;

impl Render for VolumeDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

fn audio_field(index: usize) -> AudioField {
    [AudioField::Output, AudioField::Input, AudioField::Ringtone][index]
}
fn audio_selection(snapshot: &Snapshot, field: usize) -> &str {
    match field {
        1 => &snapshot.audio_config.input,
        2 => &snapshot.audio_config.alert,
        _ => &snapshot.audio_config.output,
    }
}
fn audio_options(cx: &App, snapshot: &Snapshot, field: usize) -> Vec<(String, String)> {
    let mut options = vec![(
        String::new(),
        tr(
            cx,
            if field == 2 {
                "Same as output"
            } else {
                "System default"
            },
        )
        .into(),
    )];
    let kind = if field == 1 {
        NodeKind::Input
    } else {
        NodeKind::Output
    };
    for node in snapshot.audio_nodes.iter().filter(|node| node.kind == kind) {
        let description = if node.description.trim().is_empty() {
            &node.name
        } else {
            &node.description
        };
        let mut label = domain::clamp_text(description, MAX_FIELD_LENGTH);
        if node.is_default {
            label.push_str(tr(cx, " (current system default)"));
        }
        options.push((node.name.clone(), label));
    }
    let selected = audio_selection(snapshot, field);
    if !options.iter().any(|o| o.0 == selected) {
        options.push((
            selected.into(),
            format!(
                "{} ({})",
                domain::clamp_text(selected, MAX_FIELD_LENGTH),
                tr(cx, "unavailable")
            ),
        ));
    }
    options
}

fn display_peer(cx: &App, peer: &str) -> String {
    if peer.trim().is_empty() {
        tr(cx, "Unknown peer").into()
    } else {
        domain::clamp_text(peer, domain::MAX_PEER_DISPLAY_LENGTH)
    }
}
fn short_registration(snapshot: &Snapshot) -> &'static str {
    if snapshot.state.registered {
        return "Registered";
    }
    match snapshot.state.registration {
        RegistrationState::Registering => "Registering",
        RegistrationState::Failed => "Failed",
        RegistrationState::Unregistered => "Offline",
        RegistrationState::Registered => "Registered",
        _ => "Unknown",
    }
}
fn registration_text(cx: &App, snapshot: &Snapshot) -> String {
    if snapshot.state.registration_detail.is_empty() {
        tr(cx, short_registration(snapshot)).into()
    } else {
        let detail = &snapshot.state.registration_detail;
        let translated = if let Some(reason) = detail.strip_prefix("registration failed: ") {
            format!("{}: {}", tr(cx, "registration failed"), reason)
        } else {
            tr(cx, detail).to_owned()
        };
        domain::clamp_text(&translated, domain::MAX_COMMAND_ERROR)
    }
}
fn registration_tone(snapshot: &Snapshot) -> Tone {
    if snapshot.state.registered || snapshot.state.registration == RegistrationState::Registered {
        Tone::Ok
    } else if snapshot.state.registration == RegistrationState::Failed {
        Tone::Bad
    } else {
        Tone::Warn
    }
}
fn duration(start: Option<DateTime<Utc>>, end: DateTime<Utc>) -> String {
    let seconds = start
        .map(|start| (end - start).num_seconds().max(0))
        .unwrap_or(0);
    if seconds >= 3600 {
        format!(
            "{:02}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}
fn history_result(cx: &App, call: &HistoryEntry) -> String {
    match call.outcome {
        CallOutcome::Connected => call
            .ended_at
            .map(|end| duration(call.connected_at, end))
            .unwrap_or_else(|| "00:00".into()),
        CallOutcome::Missed => tr(cx, "Missed").into(),
        CallOutcome::Rejected => tr(cx, "Rejected").into(),
        CallOutcome::RejectedDnd => tr(cx, "DND").into(),
        CallOutcome::RejectedBusy => tr(cx, "Busy").into(),
        CallOutcome::Canceled => tr(cx, "Canceled").into(),
        _ => tr(cx, "Not connected").into(),
    }
}
fn history_time(cx: &App, ended: Option<DateTime<Utc>>, now: DateTime<Utc>) -> String {
    let Some(ended) = ended else {
        return tr(cx, "Unknown").into();
    };
    let local = ended.with_timezone(&Local);
    let today = now.with_timezone(&Local).date_naive();
    if local.date_naive() == today {
        format!("{} {}", tr(cx, "Today"), local.format("%H:%M"))
    } else if Some(local.date_naive()) == today.pred_opt() {
        format!("{} {}", tr(cx, "Yesterday"), local.format("%H:%M"))
    } else if preferences(cx).language == Language::German {
        local.format("%d.%m.%Y %H:%M").to_string()
    } else if local.year() != today.year() {
        local.format("%d %b %Y %H:%M").to_string()
    } else {
        local.format("%d %b %H:%M").to_string()
    }
}
fn history_identity(left: &HistoryEntry, right: &HistoryEntry) -> bool {
    left.target == right.target
        && left.started_at == right.started_at
        && left.ended_at == right.ended_at
        && left.direction == right.direction
        && left.outcome == right.outcome
        && left.connected_at == right.connected_at
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod interaction_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn durations_handle_unconnected_and_clock_skew() {
        let now = DateTime::from_timestamp(1_700_000_000, 0).unwrap();
        assert_eq!(duration(None, now), "00:00");
        assert_eq!(
            duration(Some(now + chrono::Duration::seconds(1)), now),
            "00:00"
        );
        assert_eq!(
            duration(Some(now - chrono::Duration::seconds(3661)), now),
            "01:01:01"
        );
    }
    #[test]
    fn navigation_order() {
        assert_eq!(
            View::ALL.map(View::name),
            ["Phone", "Contacts", "Account", "History", "Settings"]
        );
    }
}
