use std::borrow::Cow;

use anyhow::Result;
use gpui::{AssetSource, SharedString};

use crate::fuge::icons;

/// Fuge icons are embedded in the binary, so it needs no files at runtime.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(icons::load(path).map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(icons::list(path).map(SharedString::from).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(Assets.load("sippy/ready.svg").unwrap().is_none());
        assert!(Assets.list("sippy/").unwrap().is_empty());
    }
}
