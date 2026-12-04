//! Thin building blocks after the table in `fuge/DESIGN.md`, for the App profile.
//!
//! Each function returns an element with the Fuge look. Handlers, children and layout beyond that
//! are the caller's. `lift` is the surface for controls on the current ground: `p.raised` inside a
//! card, `p.card` inside a box, `p.card` on the page. Missing blocks get added here after the
//! model of `base.css`.

use gpui::{
    Div, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, Svg, div, prelude::FluentBuilder, px, svg,
};

use super::{
    CONTROL, CONTROL_SM, GAP, PAD, Palette, R_FULL, R_LG, R_MD, R_SM,
    type_::{self, Typeset},
};

/// Card: the surface above the page.
pub fn card(p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .p(px(PAD))
        .gap(px(GAP))
        .rounded(px(R_MD))
        .border_1()
        .border_color(p.frame)
        .bg(p.card)
}

/// A card with the accent frame, for the current entry.
pub fn card_selected(p: &Palette) -> Div {
    card(p).border_color(p.accent)
}

/// A card with the frame in the danger color.
pub fn card_alert(p: &Palette) -> Div {
    card(p).border_color(p.bad)
}

/// Box inside a card. `selected` fills it with the soft accent.
pub fn boxed(p: &Palette, selected: bool) -> Div {
    div()
        .min_w_0()
        .px(px(12.))
        .py(px(10.))
        .rounded(px(R_SM))
        .border_1()
        .border_color(p.frame)
        .bg(if selected { p.accent_soft } else { p.raised })
}

/// Title of a card: 12 px, medium, muted.
pub fn label(p: &Palette, text: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .type_(type_::XS_MEDIUM)
        .text_color(p.muted)
        .child(text)
}

/// Round state dot, 6 px. Pass `p.ok`, `p.warn_dot`, `p.bad`, `p.accent`, or `p.dim` for none.
pub fn dot(color: Hsla) -> Div {
    div().size(px(6.)).flex_none().rounded_full().bg(color)
}

/// State of a pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Ok,
    Warn,
    Bad,
}

/// Mark for a state, without interaction.
pub fn pill(p: &Palette, tone: Tone, lift: Hsla, text: impl IntoElement) -> Div {
    let (bg, fg) = match tone {
        Tone::Neutral => (lift, p.muted),
        Tone::Accent => (p.accent_soft, p.accent),
        Tone::Ok => (p.ok_soft, p.ok),
        Tone::Warn => (p.warn_soft, p.warn),
        Tone::Bad => (p.bad_soft, p.bad),
    };
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(9.))
        .py(px(2.))
        .rounded(px(R_FULL))
        .type_(type_::XS_MEDIUM)
        .bg(bg)
        .text_color(fg)
        .child(text)
}

/// Kind of a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnKind {
    /// The one main action of a view: text color as surface.
    Primary,
    /// Surface in `lift`.
    Normal,
    /// No surface until hover or press.
    Ghost,
    /// Frame and text in the danger color.
    Danger,
}

/// An icon from `fuge::icons`. GPUI paints an SVG only in its own color, it does not take the text
/// color of its parent.
pub fn icon(path: &'static str, size: f32, color: Hsla) -> Svg {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// Button with a label and an optional 14 px icon. At most one `Primary` per view.
pub fn btn(
    p: &Palette,
    id: impl Into<ElementId>,
    glyph: Option<&'static str>,
    label: &str,
    kind: BtnKind,
    lift: Hsla,
    enabled: bool,
) -> Stateful<Div> {
    let (bg, fg, press) = match kind {
        BtnKind::Primary => (p.text, p.bg, p.text_press),
        BtnKind::Normal => (lift, p.text, lift.blend(p.press)),
        BtnKind::Ghost => (Hsla::transparent_black(), p.muted, p.press),
        BtnKind::Danger => (lift, p.bad, lift.blend(p.press)),
    };
    let el = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(CONTROL))
        .px(px(14.))
        .rounded(px(R_FULL))
        .border_1()
        .border_color(if kind == BtnKind::Danger {
            p.bad
        } else {
            p.frame
        })
        .type_(type_::SM_MEDIUM)
        .whitespace_nowrap()
        .bg(bg)
        .text_color(fg)
        .children(glyph.map(|path| icon(path, 14., fg)))
        .child(label.to_string());
    pressable(el, press, enabled)
}

/// Small button for headers and toolbars, 28 px.
pub fn btn_sm(
    p: &Palette,
    id: impl Into<ElementId>,
    glyph: Option<&'static str>,
    label: &str,
    kind: BtnKind,
    lift: Hsla,
    enabled: bool,
) -> Stateful<Div> {
    btn(p, id, glyph, label, kind, lift, enabled).h(px(CONTROL_SM))
}

/// Round button with only an icon, no surface until hover. The caller sets the accessible label.
pub fn icon_btn(
    p: &Palette,
    id: impl Into<ElementId>,
    glyph: &'static str,
    enabled: bool,
) -> Stateful<Div> {
    let el = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(CONTROL))
        .flex_none()
        .rounded_full()
        .text_color(p.muted)
        .child(icon(glyph, 16., p.muted));
    pressable(el, p.press, enabled)
}

/// Hover and pressed surface, or the dimmed look of a disabled control.
fn pressable(el: Stateful<Div>, press: Hsla, enabled: bool) -> Stateful<Div> {
    if enabled {
        el.cursor_pointer()
            .hover(move |s| s.bg(press))
            .active(move |s| s.bg(press))
    } else {
        el.opacity(0.55)
    }
}

/// Container of a segmented control. Fill it with `segment`.
pub fn segments(p: &Palette, lift: Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(3.))
        .p(px(3.))
        .rounded(px(R_FULL))
        .border_1()
        .border_color(p.frame)
        .bg(lift)
}

/// One entry of `segments`. The active one has the press surface and the text color.
pub fn segment(p: &Palette, id: impl Into<ElementId>, label: &str, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(26.))
        .px(px(13.))
        .rounded(px(R_FULL))
        .type_(type_::XS_MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .text_color(if active { p.text } else { p.muted })
        .bg(if active {
            p.press
        } else {
            Hsla::transparent_black()
        })
        .child(label.to_string())
}

/// Switch for a setting: 34 by 20 px, accent when on. Put it at the right of a `setting` row.
pub fn switch(p: &Palette, on: bool) -> Div {
    let knob = div()
        .absolute()
        .top(px(2.))
        .left(px(if on { 16. } else { 2. }))
        .size(px(14.))
        .rounded_full()
        .bg(if on { p.on_accent } else { p.muted });
    div()
        .relative()
        .w(px(34.))
        .h(px(20.))
        .flex_none()
        .rounded(px(R_FULL))
        .border_1()
        .border_color(if on { p.accent } else { p.line_strong })
        .bg(if on { p.accent } else { p.track })
        .child(knob)
}

/// Card for settings rows, without vertical padding. Fill it with `setting`.
pub fn settings_card(p: &Palette) -> Div {
    card(p).py(px(0.)).gap(px(0.))
}

/// A settings row: title and optional hint at the left, the control at the right.
pub fn setting(
    p: &Palette,
    id: impl Into<ElementId>,
    title: &str,
    hint: Option<&str>,
    control: impl IntoElement,
) -> Stateful<Div> {
    let text = div()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .type_(type_::SM_MEDIUM)
                .text_color(p.text)
                .child(title.to_string()),
        )
        .children(hint.map(|hint| {
            div()
                .mt(px(3.))
                .type_(type_::XS)
                .text_color(p.muted)
                .child(hint.to_string())
        }));
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(GAP))
        .w_full()
        .min_h(px(60.))
        .py(px(12.))
        .child(text)
        .child(control)
}

/// Same as `setting`, with the separating line above it. Use it for every row after the first.
pub fn setting_after(
    p: &Palette,
    id: impl Into<ElementId>,
    title: &str,
    hint: Option<&str>,
    control: impl IntoElement,
) -> Stateful<Div> {
    setting(p, id, title, hint, control)
        .border_t_1()
        .border_color(p.line)
}

/// Group head of a list: title, then the count.
pub fn list_head(p: &Palette, title: &str, count: usize) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(36.))
        .px(px(12.))
        .type_(type_::XS_MEDIUM)
        .text_color(p.muted)
        .child(title.to_string())
        .child(div().text_color(p.dim).child(count.to_string()))
}

/// Row of a list, 44 px high without separating lines. The first child should take the free space
/// (`flex_1`), everything after it stands at the right.
pub fn list_row(p: &Palette, id: impl Into<ElementId>) -> Stateful<Div> {
    let press = p.press;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(GAP))
        .h(px(44.))
        .px(px(12.))
        .rounded(px(R_SM))
        .type_(type_::SM)
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(press))
        .active(move |s| s.bg(press))
}

/// Floating layer such as a menu or a hint: the shadow `float` plus an edge in `line_strong`.
pub fn pop(p: &Palette) -> Div {
    div()
        .p(px(8.))
        .rounded(px(R_MD))
        .border_1()
        .border_color(p.line_strong)
        .bg(p.card)
        .shadow(p.float.to_vec())
}

/// Title of a section above a card: 16 px, medium (`h3`).
pub fn section_title(p: &Palette, text: impl IntoElement) -> Div {
    div().type_(type_::LG).text_color(p.text).child(text)
}

/// Box around an input (`.input`): 32 px high, frame in `line`, surface `lift`. With `error` the
/// frame is `bad` (`aria-invalid`). Put the text element inside. The caller adds the focus frame.
pub fn input_box(p: &Palette, lift: Hsla, error: bool) -> Div {
    div()
        .flex()
        .items_center()
        .min_w_0()
        .h(px(CONTROL))
        .px(px(10.))
        .rounded(px(R_SM))
        .border_1()
        .border_color(if error { p.bad } else { p.line })
        .bg(lift)
        .type_(type_::SM)
        .text_color(p.text)
}

/// Labeled input (`.field`): the label in 13 px muted above, the input below, an error line in
/// `bad` under it when there is one. `input` comes from `input_box` or a text field built on it.
pub fn field(p: &Palette, label: &str, input: impl IntoElement, error: Option<&str>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .min_w_0()
        .child(
            div()
                .type_(type_::SM)
                .text_color(p.muted)
                .child(label.to_string()),
        )
        .child(input)
        .children(error.map(|error| {
            div()
                .type_(type_::XS)
                .text_color(p.bad)
                .child(error.to_string())
        }))
}

/// Entry of the navigation (`.nav > a`): 16 px icon and title. The current entry has the press
/// surface and the text color, the others are muted.
pub fn nav_item(
    p: &Palette,
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: &str,
    current: bool,
) -> Stateful<Div> {
    let press = p.press;
    let color = if current { p.text } else { p.muted };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(34.))
        .px(px(10.))
        .rounded(px(R_SM))
        .type_(type_::SM_MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .text_color(color)
        .bg(if current {
            p.press
        } else {
            Hsla::transparent_black()
        })
        .hover(move |s| s.bg(press))
        .child(icon(glyph, 16., color))
        .when(!label.is_empty(), |item| item.child(label.to_string()))
}

/// Mark for a category or a key (`.tag`): frame in `line`, neutral text.
pub fn tag(p: &Palette, text: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(24.))
        .px(px(10.))
        .rounded(px(R_FULL))
        .border_1()
        .border_color(p.line)
        .type_(type_::XS_MEDIUM)
        .text_color(p.text)
        .child(text)
}

/// Message in the flow of the page, for an error or a warning: soft surface, text in the tone.
pub fn banner(p: &Palette, tone: Tone, text: impl IntoElement) -> Div {
    let (bg, fg) = match tone {
        Tone::Neutral => (p.raised, p.text),
        Tone::Accent => (p.accent_soft, p.accent),
        Tone::Ok => (p.ok_soft, p.ok),
        Tone::Warn => (p.warn_soft, p.warn),
        Tone::Bad => (p.bad_soft, p.bad),
    };
    div()
        .min_w_0()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(R_SM))
        .type_(type_::SM)
        .bg(bg)
        .text_color(fg)
        .child(text)
}

/// Backdrop of a modal (`dialog.modal::backdrop`): covers the window in `scrim`, takes every click
/// and centers its child. Fill it with `modal`.
pub fn modal_backdrop(p: &Palette) -> Div {
    div()
        .occlude()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .p(px(PAD))
        .bg(p.scrim)
}

/// Detail view over the page (`dialog.modal`): `card` with the radius of detail views, the shadow
/// `float` and an edge in `line_strong`.
pub fn modal(p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .w_full()
        .max_w(px(400.))
        .p(px(20.))
        .rounded(px(R_LG))
        .border_1()
        .border_color(p.line_strong)
        .bg(p.card)
        .shadow(p.float.to_vec())
}

/// Empty state: muted text in the middle of its area. Say what to do next.
pub fn empty(p: &Palette, text: &str) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .p(px(PAD))
        .type_(type_::SM)
        .text_color(p.muted)
        .child(text.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::{icons, palette};
    use super::*;

    #[test]
    fn blocks_build_for_every_scheme() {
        for (dark, high) in [(false, false), (true, false), (false, true), (true, true)] {
            let p = palette(dark, high);
            let _ = card(p).child(label(p, "Title"));
            let _ = btn(p, "ok", None, "Save", BtnKind::Primary, p.raised, true);
            let _ = btn_sm(
                p,
                "x",
                Some(icons::X),
                "Close",
                BtnKind::Ghost,
                p.raised,
                false,
            );
            let _ = icon_btn(p, "i", icons::SETTINGS, true);
            let _ = segments(p, p.raised).child(segment(p, "a", "A", true));
            let _ = settings_card(p).child(setting(p, "s", "Sound", None, switch(p, true)));
            let _ = pop(p);
            let _ = field(
                p,
                "Name",
                input_box(p, p.card, false).child("x"),
                Some("Missing"),
            );
            let _ = nav_item(p, "n", icons::PHONE, "Phone", true);
            let _ = banner(p, Tone::Bad, "Error");
            let _ = modal_backdrop(p).child(modal(p).child(section_title(p, "Quit")));
            let _ = tag(p, "Ctrl+F");
        }
    }
}
