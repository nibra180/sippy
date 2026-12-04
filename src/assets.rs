use std::borrow::Cow;

use anyhow::Result;
use gpui::{AssetSource, SharedString};

use crate::fuge::icons;

const LOGOS: [(&str, &[u8]); 5] = [
    ("sippy/logo.svg", include_bytes!("../assets/sippy/logo.svg")),
    (
        "sippy/ready.svg",
        include_bytes!("../assets/sippy/ready.svg"),
    ),
    (
        "sippy/on-call.svg",
        include_bytes!("../assets/sippy/on-call.svg"),
    ),
    ("sippy/dnd.svg", include_bytes!("../assets/sippy/dnd.svg")),
    (
        "sippy/not-registered.svg",
        include_bytes!("../assets/sippy/not-registered.svg"),
    ),
];

/// Images and Fuge icons are compiled in, so the binary needs no files at runtime.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(icons::load(path)
            .or_else(|| {
                LOGOS
                    .iter()
                    .find(|(name, _)| *name == path)
                    .map(|(_, bytes)| *bytes)
            })
            .map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(icons::list(path)
            .chain(
                LOGOS
                    .iter()
                    .map(|(name, _)| *name)
                    .filter(|name| name.starts_with(path)),
            )
            .map(SharedString::from)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sippy_loads_as_vector_svg() {
        assert_eq!(Assets.list("sippy/").unwrap().len(), LOGOS.len());
        for (name, _) in LOGOS {
            let bytes = Assets.load(name).unwrap().unwrap();
            let svg = std::str::from_utf8(&bytes).unwrap();
            assert!(svg.starts_with("<svg"), "{name}");
            assert!(svg.contains("viewBox="), "{name}");
            assert!(svg.contains("<path"), "{name}");
            assert!(!svg.contains("<image"), "{name}");
            assert!(!svg.contains("data:image"), "{name}");
        }
        assert!(Assets.load("sippy/missing.svg").unwrap().is_none());
    }

    #[test]
    fn fuge_icons_load_as_svg() {
        assert_eq!(
            Assets.list("fuge/icons/").unwrap().len(),
            icons::ICONS.len()
        );
        for (name, _) in icons::ICONS {
            let bytes = Assets.load(name).unwrap().unwrap();
            assert!(bytes.starts_with(b"<svg"), "{name}");
        }
        assert!(Assets.load("fuge/icons/missing.svg").unwrap().is_none());
    }
}
