//! Content drawn on the theme's `accent` fill takes `accent_foreground`, the
//! color the theme pairs with that fill, rather than the page `foreground`.

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, Context, Hsla, InteractiveElement as _, IntoElement, Modifiers,
    ParentElement as _, Render, RenderOnce, Styled as _, TestAppContext, Window, div, px,
};
use gpui_component::{
    ActiveTheme as _, Selectable as _, Theme, ThemeConfig, list::ListItem,
    searchable_list::SearchableListItemElement,
};

#[derive(Default)]
struct Colors {
    built: Cell<Option<Hsla>>,
    painted: Cell<Option<Hsla>>,
}

impl Colors {
    fn inherited(&self) -> Hsla {
        let built = self.built.get().expect("the content must render");
        assert_eq!(
            self.painted.get(),
            Some(built),
            "the painted text must match"
        );
        built
    }
}

/// Record the inherited color both when composing the content and when
/// painting it. A retained row need not rebuild on every pointer move.
#[derive(IntoElement)]
struct TextColor(Rc<Colors>);

impl RenderOnce for TextColor {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        self.0.built.set(Some(window.text_style().color));
        div()
            .debug_selector(|| "content".into())
            .w(px(80.))
            .h(px(16.))
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |_, _, window, _| self.0.painted.set(Some(window.text_style().color)),
                )
                .size_full(),
            )
    }
}

struct Harness {
    build: Box<dyn Fn(TextColor) -> AnyElement>,
    color: Rc<Colors>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The test pointer starts at the window origin. A row filling the
        // root would already be hovered at first paint, so moving to its
        // center would never exercise an actual hover transition.
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .debug_selector(|| "outside".into())
                    .h(px(32.))
                    .flex_none(),
            )
            .child((self.build)(TextColor(self.color.clone())))
    }
}

/// A light theme whose accent is a saturated blue, so the foreground it pairs
/// with that fill (white) differs from the page foreground (near black).
fn init_blue_accent_theme(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        let config = serde_json::from_value::<ThemeConfig>(serde_json::json!({
            "name": "Blue Accent",
            "mode": "light",
            "colors": {
                "foreground": "#0a0a0a",
                "accent.background": "#2563eb",
                "accent.foreground": "#ffffff"
            }
        }))
        .unwrap();
        Theme::global_mut(cx).apply_config(&Rc::new(config));
    });
}

/// The text color that `build`'s element passes to the content it wraps,
/// with the pointer resting on that content when `hovered`.
fn content_color(
    cx: &mut TestAppContext,
    hovered: bool,
    build: impl Fn(TextColor) -> AnyElement + 'static,
) -> Hsla {
    let color = Rc::new(Colors::default());
    let (_, cx) = cx.add_window_view({
        let color = color.clone();
        move |_, _| Harness {
            build: Box::new(build),
            color,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let resting = color.inherited();
    if hovered {
        let outside = cx.debug_bounds("outside").expect("space outside the row");
        let content = cx
            .debug_bounds("content")
            .expect("the content must lay out");
        assert!(!outside.contains(&content.center()));
        cx.simulate_mouse_move(content.center(), None, Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let active = color.inherited();
        cx.simulate_mouse_move(outside.center(), None, Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(color.inherited(), resting, "leaving restores the row color");
        return active;
    }
    resting
}

#[gpui::test]
fn searchable_list_cursor_and_hover_rows_use_accent_foreground(cx: &mut TestAppContext) {
    init_blue_accent_theme(cx);
    let (foreground, accent_foreground) =
        cx.update(|cx| (cx.theme().foreground, cx.theme().accent_foreground));

    let row = |selected| {
        move |content: TextColor| {
            SearchableListItemElement::new(0)
                .selected(selected)
                .child(content)
                .into_any_element()
        }
    };
    assert_eq!(content_color(cx, false, row(true)), accent_foreground);
    assert_eq!(content_color(cx, false, row(false)), foreground);
    // A hovered row takes a translucent accent fill.
    assert_eq!(content_color(cx, true, row(false)), accent_foreground);
}

#[gpui::test]
fn list_item_accent_selection_uses_accent_foreground(cx: &mut TestAppContext) {
    init_blue_accent_theme(cx);
    let (foreground, accent_foreground) =
        cx.update(|cx| (cx.theme().foreground, cx.theme().accent_foreground));
    let row = |content: TextColor| {
        ListItem::new("row")
            .selected(true)
            .child(content)
            .into_any_element()
    };

    // The default active highlight is a faint tint, which keeps `foreground`.
    assert_eq!(content_color(cx, false, row), foreground);

    cx.update(|cx| Theme::global_mut(cx).list.active_highlight = false);
    assert_eq!(content_color(cx, false, row), accent_foreground);
}
