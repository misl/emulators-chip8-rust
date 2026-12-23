use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::{prelude::*, *};

use crate::accessibility::A11yExt as _;

/// The app icon as a pre-rendered PNG; drawing the SVG on every layout is slow.
const APP_ICON_PNG: &[u8] =
    include_bytes!("../../../assets/app-icon/hicolor/512x512/apps/mod-runr.png");

pub struct AboutPage {
    icon: std::sync::Arc<Image>,
}

impl AboutPage {
    pub fn new() -> Self {
        Self {
            icon: std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, APP_ICON_PNG.to_vec())),
        }
    }
}

impl Default for AboutPage {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for AboutPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = crate::i18n::localize("about_title");
        // From Cargo.toml; a locale string here would drift out of sync.
        let version = format!("{} v{}", crate::app::APP_NAME, env!("CARGO_PKG_VERSION"));

        // Scale with the window: a third of the shorter side, within sane bounds.
        let viewport = window.viewport_size();
        let side = (f32::from(viewport.width.min(viewport.height)) / 3.0).clamp(96.0, 512.0);

        v_flex()
            .min_h_full()
            .items_center()
            .justify_center()
            .gap_4()
            .child(
                img(self.icon.clone())
                    .id("about-icon")
                    .a11y(Role::Image, crate::app::APP_NAME)
                    .size(px(side))
                    .object_fit(ObjectFit::Contain),
            )
            .child(
                div()
                    .id("about-title")
                    .a11y(Role::Heading, title.clone())
                    .aria_level(1)
                    .text_2xl()
                    .child(title),
            )
            .child(
                div()
                    .id("about-version")
                    .a11y(Role::Paragraph, version.clone())
                    .text_color(cx.theme().muted_foreground)
                    .child(version),
            )
    }
}
