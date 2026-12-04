# Sippy

## Design

The interface follows Fuge. Rules: `fuge/DESIGN.md`. Fuge is written for CSS. Here the same rules apply to GPUI elements, with the App profile.

- Colors come only from `fuge::palette(dark, high)`. New colors belong in `fuge.json`, then `node tools/fuge-gpui.mjs`. Do not change `src/fuge/tokens.rs` by hand.
- Sizes and type come from `src/fuge/mod.rs` (`fuge::GAP`, `fuge::R_MD`, `fuge::type_::SM` and so on). Building blocks from DESIGN.md live in `src/fuge/ui.rs`. If one is missing, add it there after the model of `base.css`.
- Inter is embedded from `assets/fuge/fonts/`. Call `fuge::register_fonts` at startup and use `fuge::FAMILY`.
- Icons come from `~/Private/dev/fuge/icons/`. Copy them unchanged to `assets/fuge/icons/` and enter them in `src/fuge/icons.rs`. SVG icons need their color set on the element: GPUI does not inherit it (`fuge::ui::icon` takes a color).
- Before finishing a change to the interface: `node tools/fuge-gpui.mjs --check` and screenshots of the affected views in light and dark.
- Whoever changes the search for fixed colors in `tools/fuge-gpui.mjs` runs `node --test tools/fuge-gpui.test.mjs`.
