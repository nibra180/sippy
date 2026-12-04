use gpui::{App, Global};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    English,
    German,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// "omarchy" is a removed theme; old settings files still load and show Dark.
    #[default]
    #[serde(alias = "omarchy")]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub language: Language,
    pub theme: Theme,
}

impl Global for Preferences {}

pub fn preferences(cx: &App) -> Preferences {
    cx.try_global::<Preferences>().copied().unwrap_or_default()
}

/// Colors of the current theme. Sippy has no setting for high contrast, so it is always off.
pub fn palette(cx: &App) -> &'static crate::fuge::Palette {
    crate::fuge::palette(preferences(cx).theme == Theme::Dark, false)
}

pub fn tr<'a>(cx: &App, text: &'a str) -> &'a str {
    if preferences(cx).language == Language::English {
        return text;
    }
    match text {
        "Settings" => "Einstellungen",
        "Language" => "Sprache",
        "English" => "Englisch",
        "German" => "Deutsch",
        "Theme" => "Design",
        "Dark" => "Dunkel",
        "Light" => "Hell",
        "Help" => "Hilfe",
        "Navigation" => "Navigation",
        "Text fields" => "Textfelder",
        "Ctrl+1 … Ctrl+5" => "Strg+1 … Strg+5",
        "Opens Phone, Contacts, Account, History or Settings" => {
            "Öffnet Telefon, Kontakte, Konto, Verlauf oder Einstellungen"
        }
        "Ctrl+Tab" => "Strg+Tab",
        "Next view" => "Nächste Ansicht",
        "Ctrl+Shift+Tab" => "Strg+Umschalt+Tab",
        "Previous view" => "Vorherige Ansicht",
        "Ctrl+F" => "Strg+F",
        "Jumps to the contact search" => "Springt zur Kontaktsuche",
        "Shows this help" => "Zeigt diese Hilfe",
        "Typing" => "Tippen",
        "Enters the number, even after Esc" => "Schreibt ins Wahlfeld, auch nach Esc",
        "Dials the number" => "Wählt die Nummer",
        "0-9, * and #" => "0-9, * und #",
        "Sends DTMF while the keypad is open" => "Sendet DTMF bei offenem Tastenfeld",
        "Next field" => "Nächstes Feld",
        "Shift+Tab" => "Umschalt+Tab",
        "Previous field" => "Vorheriges Feld",
        "Leaves the field and cancels a new contact" => {
            "Verlässt das Feld und verwirft einen neuen Kontakt"
        }
        "Saves a new contact from the address field" => {
            "Speichert im Adressfeld einen neuen Kontakt"
        }
        "Phone" => "Telefon",
        "Contacts" => "Kontakte",
        "Audio" => "Audio",
        "Account" => "Konto",
        "History" => "Verlauf",
        "Number or SIP address" => "Nummer oder SIP-Adresse",
        "Search contacts" => "Kontakte suchen",
        "Display name" => "Anzeigename",
        "Extension" => "Nebenstelle",
        "Defaults to server" => "Standardmäßig wie Server",
        "Defaults to user" => "Standardmäßig wie Benutzer",
        "Leave blank to keep saved password" => {
            "Leer lassen, um das gespeicherte Passwort zu behalten"
        }
        "DND" => "Nicht stören",
        "Decline" => "Ablehnen",
        "Answer" => "Annehmen",
        "Mute" => "Stummschalten",
        "Keypad" => "Tastenfeld",
        "Hold" => "Halten",
        "Return to call" => "Zurück zum Anruf",
        "Add contact" => "Kontakt hinzufügen",
        "Name" => "Name",
        "SIP address" => "SIP-Adresse",
        "Save contact" => "Kontakt speichern",
        "Cancel" => "Abbrechen",
        "Add" => "Hinzufügen",
        "Dial" => "Anrufen",
        "No matching contacts." => "Keine passenden Kontakte.",
        "Restart Sippy to ring on the selected ringtone output." => {
            "Sippy neu starten, um die gewählte Klingeltonausgabe zu verwenden."
        }
        "Output" => "Ausgabe",
        "Input" => "Eingabe",
        "Ringtone" => "Klingelton",
        "Output volume" => "Ausgabelautstärke",
        "Unavailable" => "Nicht verfügbar",
        "unavailable" => "nicht verfügbar",
        "Server" => "Server",
        "User" => "Benutzer",
        "Domain" => "Domain",
        "Login" => "Anmeldename",
        "Password" => "Passwort",
        "TLS and SRTP" => "TLS und SRTP",
        "Save account" => "Konto speichern",
        "No calls yet." => "Noch keine Anrufe.",
        "Error" => "Fehler",
        "Muted" => "Stummgeschaltet",
        "DND on" => "Nicht stören an",
        "A call is in progress. Quit anyway?" => "Ein Anruf läuft. Trotzdem beenden?",
        "Quit" => "Beenden",
        "Stay" => "Bleiben",
        "Incoming call" => "Eingehender Anruf",
        "Calling…" => "Anruf läuft…",
        "On hold" => "Gehalten",
        "Same as output" => "Wie Ausgabe",
        "System default" => "Systemstandard",
        " (current system default)" => " (aktueller Systemstandard)",
        "Unknown peer" => "Unbekannter Teilnehmer",
        "Registered" | "registered" => "Registriert",
        "registering" => "Registrierung läuft",
        "unregistered" => "Nicht registriert",
        "registration failed" => "Registrierung fehlgeschlagen",
        "Registering" => "Registrierung läuft",
        "Failed" => "Fehlgeschlagen",
        "Offline" => "Offline",
        "Unknown" => "Unbekannt",
        "Missed" => "Verpasst",
        "Rejected" => "Abgelehnt",
        "Busy" => "Besetzt",
        "Canceled" => "Abgebrochen",
        "Not connected" => "Nicht verbunden",
        "Today" => "Heute",
        "Yesterday" => "Gestern",
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn defaults_and_global_preferences(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            assert_eq!(preferences(cx), Preferences::default());
            assert_eq!(preferences(cx).language, Language::English);
            assert_eq!(preferences(cx).theme, Theme::Dark);
            assert_eq!(tr(cx, "Phone"), "Phone");
            let dark = palette(cx);
            assert!(std::ptr::eq(dark, crate::fuge::palette(true, false)));
            cx.set_global(Preferences {
                language: Language::German,
                theme: Theme::Light,
            });
            assert_eq!(tr(cx, "Phone"), "Telefon");
            assert_eq!(
                tr(cx, "Leave blank to keep saved password"),
                "Leer lassen, um das gespeicherte Passwort zu behalten"
            );
            let unknown = String::from("sip:alice@example.com");
            assert_eq!(tr(cx, &unknown), unknown);
            let light = palette(cx);
            assert!(std::ptr::eq(light, crate::fuge::palette(false, false)));
            assert!(dark.bg.l < light.bg.l);
            assert_ne!(dark.text, light.text);
            assert_ne!(dark.accent, light.accent);
        });
    }
}
