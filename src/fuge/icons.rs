//! Lucide icons from the Fuge repository, copied unchanged to `assets/fuge/icons/`.
//!
//! A new icon: copy the file from `~/Private/dev/fuge/icons/` and add it to `ICONS`. The path
//! goes to `gpui::svg().path(..)`, so `load` and `list` must be reachable from the app's
//! `AssetSource` (see `src/assets.rs`). Color comes from `text_color`, size from `size`.

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        $(pub const $name: &str = concat!("fuge/icons/", $file, ".svg");)*

        /// Every Fuge icon as (asset path, SVG source).
        pub const ICONS: &[(&str, &[u8])] = &[
            $(($name, include_bytes!(concat!("../../assets/fuge/icons/", $file, ".svg"))),)*
        ];
    };
}

icons! {
    BELL_OFF => "bell-off",
    BOOK_USER => "book-user",
    CHECK => "check",
    CHEVRON_DOWN => "chevron-down",
    CHEVRON_RIGHT => "chevron-right",
    CIRCLE_HELP => "circle-help",
    DELETE => "delete",
    GRIP => "grip",
    HISTORY => "history",
    MIC_OFF => "mic-off",
    PAUSE => "pause",
    PHONE => "phone",
    PHONE_INCOMING => "phone-incoming",
    PHONE_MISSED => "phone-missed",
    PHONE_OFF => "phone-off",
    PHONE_OUTGOING => "phone-outgoing",
    PLUS => "plus",
    SEARCH => "search",
    SETTINGS => "settings",
    TRASH => "trash-2",
    USER_ROUND => "user-round",
    X => "x",
}

/// The SVG source for an asset path such as `fuge/icons/x.svg`.
pub fn load(path: &str) -> Option<&'static [u8]> {
    ICONS
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, bytes)| *bytes)
}

/// The asset paths that start with `prefix`.
pub fn list(prefix: &str) -> impl Iterator<Item = &'static str> {
    ICONS
        .iter()
        .map(|(name, _)| *name)
        .filter(move |name| name.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_lucide_stroke_icon() {
        assert_eq!(list("fuge/icons/").count(), ICONS.len());
        for (name, bytes) in ICONS {
            let svg = std::str::from_utf8(bytes).unwrap();
            assert!(svg.starts_with("<svg"), "{name}");
            assert!(svg.contains("stroke-width=\"1.75\""), "{name}");
            assert!(svg.contains("currentColor"), "{name}");
        }
        assert!(load(X).is_some());
        assert!(load("fuge/icons/missing.svg").is_none());
    }
}
