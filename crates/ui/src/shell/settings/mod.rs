//! The settings: a dialog over the shell with a column of tabs on the left
//! and the chosen tab's sections on the right. A change applies at once. The
//! close control, Escape or a click outside the dialog closes it, and while
//! it is up nothing behind it takes the keys.
mod accounts;
pub mod agents;
pub mod appearance;
pub mod controls;
pub mod general;
mod plugins;

use crate::shell::widgets::ui;
use std::{cell::Cell, rc::Rc};

use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::input::InputState;
use gpui_kit::{
    AnyElement, Bounds, Context, Corners, Div, Entity, EventEmitter, FocusHandle, FontWeight,
    InteractiveElement, MouseButton, PaintQuad, ParentElement, Pixels, Render, ScrollEvent, Size,
    Stateful, Styled, Subscription, TestSupportExt as _, Window, black, canvas, div, fill, point,
    prelude::*, px, size, white,
};
use rust_i18n::t;

use super::{
    backdrop::Preset,
    prefs::{Locale, Prefs, ThemeModeChoice},
    shortcuts,
    sidebar::brand_mark,
    widgets::{horizontal, icon, label, modal_veil},
};
use crate::{
    placeholder::{Agent, Detection},
    theme::{SettingsColors, settings_colors},
};

/// The dialog's size, its frame included, and the radius of its corners.
pub const WIDTH: f32 = 880.;
pub const HEIGHT: f32 = 636.;
const RADIUS: f32 = 14.;
/// The frame is a line around the fill, a point wide, with a darker halo
/// just outside it. The line is brighter over the middle of the top, and a
/// glow as tall again sits under it there. The column's right edge is such a
/// line too.
const FRAME: f32 = 1.;
const DIVIDER: f32 = 1.;
/// The glow under the line along the top: a little below the line, and how
/// tall it is.
const GLOW_OVER: f32 = 0.2;
const GLOW_HEIGHT: f32 = 1.8;
/// The least room the dialog leaves around itself in a window smaller than it.
const MARGIN: f32 = 16.;
/// The column of tabs on the left, the room it keeps on either side of its
/// contents, where its title begins and how far below it the first tab does.
const COLUMN: f32 = 191.;
const COLUMN_INSET: f32 = 15.;
const TITLE_INSET: f32 = 22.;
const TITLE_TOP: f32 = 18.1;
/// The room under the title's line, before the first tab.
const UNDER_TITLE: f32 = 17.3;
/// A tab of the column: how tall it is and how its corners turn, the room
/// between its icon and its name, and under the last one.
const TAB_HEIGHT: f32 = 36.;
const TAB_RADIUS: f32 = 11.5;
const TAB_GAP: f32 = 4.;
const UNDER_TABS: f32 = 12.3;
/// The band above the sections, its rule excluded, and where its name, its
/// summary and its controls stand in it.
const HEADER: f32 = 79.;
/// The rule under the band, and the shadow under the rule.
const RULE: f32 = 1.43;
const SHADOW: f32 = 1.;
const HEADER_SIDE: f32 = 24.;
const HEADER_NAME_TOP: f32 = 19.2;
const HEADER_SUMMARY_TOP: f32 = 48.1;
/// The reset button's top and its right edge, and the close button's box.
const RESET_TOP: f32 = 28.6;
const RESET_RIGHT: f32 = 60.8;
const CLOSE_TOP: f32 = 28.;
const CLOSE_RIGHT: f32 = 23.3;
const CLOSE_GLYPH: f32 = 17.;
/// What the sections keep to the band above them, to either side of the pane
/// and to the bottom of the dialog, and under the first of them. The others
/// stand a point lower, as [`controls::lower`] says.
const BODY_TOP: f32 = 17.6;
const BODY_SIDE: f32 = 25.15;
const BODY_END: f32 = 23.4;
const BODY_BOTTOM: f32 = 10.4;
const SECTION_GAP: f32 = 13.3;
/// The line along the right of the pane the sections are in: how wide, how
/// far from the pane's edge, from its top and from the dialog's bottom it
/// is, and how far its start reaches.
const RAIL: f32 = 1.43;
const RAIL_SIDE: f32 = 2.6;
const RAIL_TOP: f32 = 4.7;
const RAIL_BOTTOM: f32 = 9.3;
const RAIL_HEAD: f32 = 22.9;
/// The card at the bottom of the column: how tall, and the room on its right,
/// which is less than the tabs keep.
const ABOUT_HEIGHT: f32 = 48.8;
const ABOUT_INSET: f32 = 13.4;

/// Short labels unique to these panes, in Locale::ALL order.
fn local(strings: [&'static str; 6]) -> &'static str {
    strings[Locale::current() as usize]
}

pub(super) fn theme_modes() -> [(ThemeModeChoice, &'static str); 3] {
    [
        (
            ThemeModeChoice::System,
            local([
                "跟随系统",
                "System",
                "跟隨系統",
                "システム",
                "시스템",
                "Sistema",
            ]),
        ),
        (
            ThemeModeChoice::Light,
            local(["浅色", "Light", "淺色", "ライト", "라이트", "Claro"]),
        ),
        (
            ThemeModeChoice::Dark,
            local(["深色", "Dark", "深色", "ダーク", "다크", "Oscuro"]),
        ),
    ]
}

/// In-memory examples only: changing these controls never configures a
/// display, opens a network connection or writes terminal preferences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preview {
    pub rain: u8,
    pub lightning: u8,
    pub ansi: bool,
    pub terminal_contrast: bool,
    pub wechat: bool,
    pub ip: bool,
    pub per_screen: bool,
    pub external_images: bool,
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            rain: 2,
            lightning: 1,
            ansi: false,
            terminal_contrast: true,
            wechat: false,
            ip: true,
            per_screen: false,
            external_images: false,
        }
    }
}

/// The tabs of the settings, in the order the column lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Appearance,
    General,
    Agents,
    Proxy,
    System,
    Plugins,
}

impl Tab {
    /// Every tab, in the order of the column.
    pub const ALL: [Self; 6] = [
        Self::Appearance,
        Self::General,
        Self::Agents,
        Self::Proxy,
        Self::System,
        Self::Plugins,
    ];

    /// What the column and the band call the tab.
    pub(super) fn name(self) -> String {
        match self {
            Self::Appearance => t!("settings.tab.appearance"),
            Self::General => t!("settings.tab.general"),
            Self::Agents => t!("settings.tab.agents"),
            Self::Proxy => t!("settings.proxy"),
            Self::System => {
                return local([
                    "系统与权限",
                    "System & access",
                    "系統與權限",
                    "システムと権限",
                    "시스템 및 권한",
                    "Sistema y permisos",
                ])
                .into();
            }
            Self::Plugins => {
                return local([
                    "插件",
                    "Plugins",
                    "外掛",
                    "プラグイン",
                    "플러그인",
                    "Complementos",
                ])
                .into();
            }
        }
        .to_string()
    }

    /// The line under the tab's name in the band, saying what the tab holds.
    fn summary(self) -> String {
        match self {
            Self::Appearance => t!("settings.tab.appearance_sub"),
            Self::General => {
                return format!("{} · {}", t!("settings.language"), t!("settings.workspace"));
            }
            Self::Agents => t!("settings.tab.agents_sub"),
            Self::Proxy => t!("ui.preview_only_no_network_request"),
            Self::System => t!("ui.preview_only_no_system_changes"),
            Self::Plugins => {
                return format!("{} · {}", t!("companion.wechat"), plugins::ip_check());
            }
        }
        .to_string()
    }

    /// The icon before the tab's name in the column.
    fn icon(self) -> IconName {
        match self {
            Self::Appearance => IconName::Palette,
            Self::General => IconName::SlidersHorizontal,
            Self::Agents => IconName::Bot,
            Self::Proxy => IconName::Network,
            Self::System => IconName::BadgeCheck,
            Self::Plugins => IconName::Grid2x2,
        }
    }
}

/// What the settings asks the shell for.
pub enum SettingsEvent {
    /// A choice changed. The shell keeps it and applies what has an effect.
    Changed(Prefs),
    Guide,

    Diagnostics,

    Connection(usize, usize),
    WeChatRemote,
    IpCheck,
    About,
    Close,
}

/// The settings while they are open. The shell creates them with the choices
/// as they stand and drops them when they close.
pub struct Settings {
    pub(super) profiles: Vec<super::workbench::Profile>,
    account: Option<accounts::Editor>,
    removal: Option<usize>,
    pub(super) permissions: [u8; 2],
    auth: Option<(usize, bool)>,
    pub(super) profile_backup: Option<(Option<usize>, super::workbench::Profile)>,

    font_open: bool,
    feedback: Option<String>,
    prefs: Prefs,
    /// Each agent and what the detection found of it.
    pub(super) synced: [bool; crate::placeholder::TOOL_SLOTS],
    agents: Vec<(Agent, Detection)>,
    tab: Tab,
    /// How far down the sections are scrolled.
    offset: f32,
    /// How tall the sections were on the last frame, padding included.
    content: Rc<Cell<f32>>,
    /// How tall their window was on the last frame.
    viewport: f32,
    focus: FocusHandle,
    /// The addresses that bypass the proxy, and the proxy of the user's own.
    bypass: Entity<InputState>,
    address: Entity<InputState>,
    /// Reads every keystroke before anything else does, for Escape.
    _interceptor: Subscription,
    _displays: Subscription,
    _window_display: Subscription,
    pub(super) preview_display: Option<gpui_kit::DisplayId>,
}

impl EventEmitter<SettingsEvent> for Settings {}

impl Settings {
    /// The settings showing `prefs` and what the detection `found` of each
    /// agent, with the Appearance tab from the top.
    pub fn new(
        prefs: Prefs,
        found: Vec<(Agent, Detection)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        // The dialog takes the focus, so that its own context hears the keys
        // and the shell's shortcuts behind it do not.
        focus.focus(window, cx);
        let mut field = |placeholder: &str, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder.to_string()))
        };
        let bypass = field(&t!("settings.proxy_bypass_placeholder"), cx);
        let address = field(&t!("settings.proxy_address_placeholder"), cx);
        let settings = cx.entity().downgrade();
        let owner = window.window_handle();
        let interceptor = cx.intercept_keystrokes(move |event, w, cx| {
            if owner != w.window_handle() {
                return;
            }
            if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
                if let Some(settings) = settings.upgrade() {
                    settings.update(cx, |s, c| s.dismiss(w, c));
                }
                // The keystroke is the dialog's, even when a field has the focus.
                cx.stop_propagation();
            }
        });
        let refresh = cx.entity().downgrade();
        let displays = cx.observe_displays(move |_, c| {
            if let Some(view) = refresh.upgrade() {
                view.update(c, |_, c| c.notify());
            }
        });
        let window_display = cx.observe_window_display(window, |_, _, c| c.notify());
        Self {
            prefs,
            profiles: Vec::new(),
            account: None,
            removal: None,
            permissions: [1, 1],
            auth: None,
            profile_backup: None,
            synced: super::native::DEFAULT_SYNCED,
            agents: found,
            font_open: false,
            feedback: None,
            tab: Tab::Appearance,
            offset: 0.,
            content: Rc::default(),
            viewport: 0.,
            focus,
            bypass,
            address,
            _interceptor: interceptor,
            _displays: displays,
            _window_display: window_display,
            preview_display: None,
        }
    }

    pub(super) fn sync_preferences(&mut self, prefs: Prefs, c: &mut Context<Self>) {
        self.prefs = prefs;
        c.notify()
    }

    /// Mirror an appearance change from the shell without emitting it back.
    pub(super) fn system_mode(&mut self, light: bool, cx: &mut Context<Self>) {
        if self.prefs.theme_mode == ThemeModeChoice::System {
            self.prefs.select_theme_mode(ThemeModeChoice::System, light);
            cx.notify();
        }
    }

    pub(super) fn refresh_language(
        &mut self,
        locale: super::Locale,
        w: &mut Window,
        c: &mut Context<Self>,
    ) {
        self.prefs.locale = locale;
        self.bypass.update(c, |i, c| {
            i.set_placeholder(t!("settings.proxy_bypass_placeholder").to_string(), w, c)
        });
        self.address.update(c, |i, c| {
            i.set_placeholder(t!("settings.proxy_address_placeholder").to_string(), w, c)
        });
        self.feedback = None;
        c.notify();
    }
    pub(super) fn fields(&self, cx: &gpui_kit::App) -> [String; 2] {
        [
            self.address.read(cx).value().to_string(),
            self.bypass.read(cx).value().to_string(),
        ]
    }
    pub(super) fn restore_fields(
        &mut self,
        values: &[String; 2],
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (field, value) in [&self.address, &self.bypass].into_iter().zip(values) {
            field.update(cx, |i, c| i.set_value(value.clone(), w, c));
        }
    }
    pub(super) fn feedback(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.feedback = Some(text.into());
        cx.notify()
    }
    /// The choices as they stand now.
    pub fn prefs(&self) -> Prefs {
        self.prefs
    }

    /// The tab shown.
    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// What has the focus while the settings are up.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// How far down the sections are scrolled, in points.
    pub fn offset(&self) -> f32 {
        self.offset
    }

    /// Show `tab` from its top.
    pub fn show(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.feedback = None;
        self.font_open = false;
        self.account = None;
        self.removal = None;
        self.auth = None;
        self.tab = tab;
        self.offset = 0.;
        cx.notify();
    }

    /// Show the scene `preset`.
    pub fn choose_scene(&mut self, preset: Preset, cx: &mut Context<Self>) {
        self.update(|prefs| prefs.scene = preset, cx);
    }

    /// Change the choices with `change` and tell the shell.
    fn update(&mut self, change: impl FnOnce(&mut Prefs), cx: &mut Context<Self>) {
        change(&mut self.prefs);
        cx.emit(SettingsEvent::Changed(self.prefs));
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(SettingsEvent::Close);
    }

    /// Escape dismisses only the innermost interaction. Restore the settings
    /// context when the focused field is removed along with its editor.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.removal.take().is_some()
            || self.auth.take().is_some()
            || self.dismiss_account_layer()
            || std::mem::take(&mut self.font_open)
        {
            self.feedback = None;
            self.focus.focus(window, cx);
            cx.notify();
        } else {
            self.close(cx);
        }
    }

    /// Scroll the sections down by `delta` points.
    fn scroll_by(&mut self, delta: f32, cx: &mut Context<Self>) {
        let offset = self.clamp(self.offset + delta);
        if offset != self.offset {
            self.offset = offset;
            cx.notify();
        }
    }

    /// The scroll that keeps the end of the sections in view, unless they are
    /// shorter than their window.
    fn clamp(&self, offset: f32) -> f32 {
        offset.clamp(0., (self.content.get() - self.viewport).max(0.))
    }

    /// The column of tabs: the dialog's title, a tab for each part of the
    /// settings, and the card of the application at the bottom.
    fn column(&self, cx: &mut Context<Self>) -> ObservedElement<Stateful<Div>> {
        let colors = settings_colors(cx);
        div()
            .id("settings-column")
            .test_support()
            .w(px(COLUMN))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .rounded_tl(px(RADIUS - FRAME))
            .rounded_bl(px(RADIUS - FRAME))
            .bg(colors.fill)
            .child(
                controls::line(&t!("settings.title"), 11., FontWeight::MEDIUM, colors.faint)
                    .pl(px(TITLE_INSET))
                    .pt(px(TITLE_TOP)),
            )
            .child(div().h(px(UNDER_TITLE)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(TAB_GAP))
                    .children(Tab::ALL.iter().map(|tab| self.tab_button(*tab, cx))),
            )
            .child(div().flex_1())
            .child(self.about(cx))
    }

    /// A tab of the column, highlighted while it is the one shown.
    fn tab_button(&self, tab: Tab, cx: &mut Context<Self>) -> AnyElement {
        let colors = settings_colors(cx);
        let chosen = tab == self.tab;
        let name = tab.name();
        div()
            .id(controls::numbered("settings-tab", tab as usize))
            .test_support()
            .aria_label(name.clone())
            .mx(px(COLUMN_INSET))
            .h(px(TAB_HEIGHT))
            .flex_shrink_0()
            .pl(px(9.9))
            .pr(px(11.))
            .flex()
            .items_center()
            .rounded(px(TAB_RADIUS))
            .border_1()
            .border_color(if chosen {
                colors.selected_border
            } else {
                colors.fill
            })
            .when(chosen, |tab| tab.bg(colors.selected_fill))
            .when(!chosen, |tab| {
                tab.hover(|style| style.bg(colors.selected_fill.opacity(0.55)))
            })
            .cursor_pointer()
            .child(icon(
                tab.icon(),
                14.,
                if chosen {
                    colors.accent_text
                } else {
                    colors.faint
                },
            ))
            .child(div().w(px(9.6)))
            .child(
                controls::line(
                    &name,
                    13.,
                    if chosen {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    },
                    if chosen { colors.text } else { colors.muted },
                )
                .min_w_0()
                .truncate(),
            )
            .when(tab == Tab::Agents, |tab| {
                tab.child(div().flex_1()).child(
                    div()
                        .id("settings-tally")
                        .test_support()
                        .aria_label(t!(
                            "settings.agents_tally",
                            count = agents::tally(&self.agents, &self.synced)
                        ))
                        .child(controls::line(
                            &agents::tally(&self.agents, &self.synced),
                            11.,
                            FontWeight::NORMAL,
                            colors.faint,
                        )),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus.focus(window, cx);
                if this.tab != tab {
                    this.show(tab, cx)
                } else {
                    this.offset = 0.;
                    cx.notify()
                }
            }))
            .into_any_element()
    }

    /// The card at the bottom of the column: the application's mark, its name
    /// and its version.
    fn about(&self, cx: &mut Context<Self>) -> ObservedElement<Stateful<Div>> {
        let colors = settings_colors(cx);
        div()
            .id("settings-about")
            .cursor_pointer()
            .on_click(cx.listener(|_, _, _, c| c.emit(SettingsEvent::About)))
            .test_support()
            .ml(px(COLUMN_INSET))
            .mr(px(ABOUT_INSET))
            .mb(px(UNDER_TABS))
            .h(px(ABOUT_HEIGHT))
            .flex_shrink_0()
            .pl(px(8.))
            .flex()
            .items_center()
            .gap(px(11.))
            .rounded(px(10.))
            .border_1()
            .border_color(colors.about_border)
            .bg(controls::slope(colors.about_from, colors.about_to))
            .child(brand_mark(28., cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.8))
                    .child(controls::line(
                        &t!("app.name"),
                        14.,
                        FontWeight::SEMIBOLD,
                        colors.text,
                    ))
                    .child(controls::line(
                        &t!("settings.version", version = VERSION),
                        11.,
                        FontWeight::NORMAL,
                        colors.about_text,
                    )),
            )
    }

    /// The band above the sections: the tab's name, what the tab holds, and
    /// at the right the way back to the defaults and the way out.
    fn header(&self, cx: &mut Context<Self>) -> ObservedElement<Stateful<Div>> {
        let colors = settings_colors(cx);
        let reset = (self.tab == Tab::Appearance).then(|| {
            div()
                .absolute()
                .right(px(RESET_RIGHT))
                .top(px(RESET_TOP))
                .child(controls::action(
                    controls::button(
                        "settings-reset",
                        &t!("settings.reset"),
                        controls::Emphasis::Normal,
                        controls::face(26., 11., 12.),
                        None,
                        cx,
                    ),
                    cx.listener(|this, _, _, cx| {
                        super::screens::reset_looks(cx);
                        this.preview_display = None;
                        this.update(Prefs::reset_appearance, cx);
                    }),
                ))
        });
        div()
            .id("settings-header")
            .test_support()
            .relative()
            .w_full()
            .h(px(HEADER))
            .flex_shrink_0()
            .rounded_tr(px(RADIUS - FRAME))
            .bg(colors.header)
            .child(
                label(&self.tab.name(), 18., FontWeight::BOLD, colors.text)
                    .absolute()
                    .left(px(HEADER_SIDE))
                    .top(px(HEADER_NAME_TOP)),
            )
            .child(
                label(&self.tab.summary(), 12., FontWeight::NORMAL, colors.label)
                    .absolute()
                    .left(px(HEADER_SIDE))
                    .top(px(HEADER_SUMMARY_TOP)),
            )
            .children(reset)
            .child(
                controls::icon_button(
                    "settings-close",
                    IconName::X,
                    28.,
                    CLOSE_GLYPH,
                    &t!("settings.close"),
                    colors.muted,
                    cx.listener(|this, _, _, cx| this.close(cx)),
                )
                .absolute()
                .right(px(CLOSE_RIGHT))
                .top(px(CLOSE_TOP)),
            )
    }

    /// The sections of the tab shown, in a window that scrolls when they are
    /// taller than it.
    fn sections(&self, window: &Window, cx: &mut Context<Self>) -> ObservedElement<Stateful<Div>> {
        let colors = settings_colors(cx);
        let tab = match self.tab {
            Tab::Appearance => appearance::render(self, window, cx).into_any_element(),
            Tab::General => general::render(self, cx).into_any_element(),
            Tab::Agents => agents::render(self, cx).into_any_element(),
            Tab::Proxy => general::proxy(self, cx).into_any_element(),
            Tab::System => general::permissions(self, cx).into_any_element(),
            Tab::Plugins => plugins::render(self, cx).into_any_element(),
        };
        // The top and the bottom of the sections report where they were
        // painted, so the scroll knows how tall they are one frame later.
        let content = self.content.clone();
        let top = canvas(
            move |bounds, _, _| {
                content.set(bounds.origin.y.as_f32());
                bounds
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .size_0();
        let content = self.content.clone();
        let bottom = canvas(
            move |bounds, _, _| {
                content.set(bounds.bottom().as_f32() - content.get());
                bounds
            },
            |_, _, _, _| {},
        )
        .absolute()
        .bottom_0()
        .size_0();
        div()
            .id("settings-sections")
            .test_support()
            .relative()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .rounded_br(px(RADIUS - FRAME))
            .bg(colors.body)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                let delta = event.delta.pixel_delta(window.line_height()).y.as_f32();
                this.scroll_by(delta, cx);
            }))
            .child(
                div()
                    .absolute()
                    .top(px(-self.offset))
                    .left_0()
                    .w_full()
                    .pt(px(BODY_TOP))
                    .pl(px(BODY_SIDE))
                    .pr(px(BODY_END))
                    .pb(px(BODY_BOTTOM))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(SECTION_GAP))
                    .child(tab)
                    .child(top)
                    .child(bottom),
            )
            .child(
                div()
                    .absolute()
                    .top(px(RAIL_TOP))
                    .bottom(px(RAIL_BOTTOM))
                    .right(px(RAIL_SIDE))
                    .w(px(RAIL))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .bg(colors.rail)
                    .child(
                        div()
                            .h(px(RAIL_HEAD))
                            .w_full()
                            .flex_shrink_0()
                            .bg(colors.rail_head),
                    ),
            )
    }
}

/// The application's version, as the card at the bottom of the column shows it.
const VERSION: &str = env!("CARGO_PKG_VERSION");

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = settings_colors(cx);
        let outer = window.bounds();
        let factor = self.prefs.scale.factor();
        let mut size = fit(outer.size);
        size.width = px((WIDTH * factor).min(outer.size.width.as_f32() - MARGIN * 2.));
        size.height = px((HEIGHT * factor).min(outer.size.height.as_f32() - MARGIN * 2.));
        self.viewport = (size.height.as_f32() - FRAME * 2. - HEADER - RULE - SHADOW).max(0.);
        self.offset = self.clamp(self.offset);

        let focus = self.focus.clone();
        div()
            .id("settings-layer")
            .test_support()
            .absolute()
            .inset_0()
            .bg(modal_veil(cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.dismiss(window, cx)),
            )
            .child(
                div()
                    .id("settings")
                    .test_support()
                    .key_context(shortcuts::SETTINGS_CONTEXT)
                    .track_focus(&focus)
                    .on_action(
                        cx.listener(|this, _: &shortcuts::ToggleSettings, _, cx| this.close(cx)),
                    )
                    .absolute()
                    .left((outer.size.width - size.width) / 2.)
                    .top((outer.size.height - size.height) / 2.)
                    .w(size.width)
                    .h(size.height)
                    .rounded(px(RADIUS))
                    .shadow_lg()
                    // A press inside the dialog is not a press outside it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        canvas(
                            |bounds, _, _| bounds,
                            move |bounds, _, window, _| paint_frame(bounds, colors, window),
                        )
                        .absolute()
                        .inset(px(-1.)),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset(px(FRAME))
                            .flex()
                            .child(self.column(cx))
                            .child(
                                div()
                                    .w(px(DIVIDER))
                                    .h_full()
                                    .flex_shrink_0()
                                    .bg(colors.divider),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .child(self.header(cx))
                                    .child(
                                        div().w_full().h(px(RULE)).flex_shrink_0().bg(colors.rule),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(SHADOW))
                                            .flex_shrink_0()
                                            .bg(colors.shadow),
                                    )
                                    .child(self.sections(window, cx)),
                            ),
                    )
                    .when_some(self.feedback.clone(), |v, text| {
                        v.child(
                            div()
                                .id("settings-feedback")
                                .occlude()
                                .test_support()
                                .absolute()
                                .bottom(px(18.))
                                .right(px(24.))
                                .rounded(px(8.))
                                .border_1()
                                .border_color(colors.card)
                                .bg(colors.button_fill)
                                .px(px(12.))
                                .py(px(8.))
                                .text_size(ui(12.))
                                .text_color(colors.text)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, c| {
                                    c.stop_propagation();
                                    this.feedback = None;
                                    c.notify()
                                }))
                                .child(format!("{text}    ×")),
                        )
                    })
                    // Over everything in the dialog: the glow under the line
                    // along the top.
                    .child(
                        canvas(
                            |bounds, _, _| bounds,
                            move |bounds, _, window, _| paint_glow(bounds, colors, window),
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
    }
}

/// The dialog's size in a window of `window` points: its own, or that minus
/// a margin on every side when the window is smaller.
fn fit(window: Size<Pixels>) -> Size<Pixels> {
    let shrink = |full: f32, room: f32| px(full.min(room.max(0.)));
    size(
        shrink(WIDTH, window.width.as_f32() - MARGIN * 2.),
        shrink(HEIGHT, window.height.as_f32() - MARGIN * 2.),
    )
}

/// The dialog's frame. `halo` is the dialog's bounds grown by a point on
/// every side: the darker halo goes in that ring, then the line, which takes
/// the first [`FRAME`] points of the dialog, and the fill. The line along the
/// top is at its brightest over the middle of the dialog and fades from there
/// to both ends.
fn paint_frame(halo: Bounds<Pixels>, colors: &SettingsColors, window: &mut Window) {
    let bounds = halo.inset(px(1.));
    window.paint_quad(fill(halo, black().opacity(HALO)).corner_radii(px(RADIUS + 1.)));
    window.paint_quad(fill(bounds, colors.frame).corner_radii(px(RADIUS)));
    let middle = bounds.origin.x + bounds.size.width / 2.;
    let from = middle - px(GLOW);
    let to = middle + px(GLOW);
    let mut strip =
        |from: Pixels, to: Pixels, radii: [f32; 2], background: gpui_kit::Background| {
            let quad: PaintQuad = fill(
                Bounds::new(point(from, bounds.origin.y), size(to - from, px(FRAME))),
                white(),
            );
            window.paint_quad(PaintQuad {
                corner_radii: Corners {
                    top_left: px(radii[0]),
                    top_right: px(radii[1]),
                    ..Default::default()
                },
                background,
                ..quad
            });
        };
    strip(
        bounds.origin.x,
        from,
        [RADIUS, 0.],
        horizontal(colors.frame, colors.sheen),
    );
    strip(from, to, [0., 0.], colors.sheen.into());
    strip(
        to,
        bounds.right(),
        [0., RADIUS],
        horizontal(colors.sheen, colors.frame),
    );
    window.paint_quad(
        fill(bounds.dilate(-px(FRAME)), colors.header).corner_radii(px(RADIUS - FRAME)),
    );
}

/// The glow under the line along the top of the dialog, in `bounds`: just
/// under the line, at its brightest over the middle of the dialog and gone
/// before both ends.
fn paint_glow(bounds: Bounds<Pixels>, colors: &SettingsColors, window: &mut Window) {
    // The glow is gone long before the corners of the fill begin to turn.
    let middle = bounds.origin.x + bounds.size.width / 2.;
    let from = middle - px(GLOW);
    let to = middle + px(GLOW);
    let top = bounds.origin.y + px(FRAME + GLOW_OVER);
    let clear = colors.header.opacity(0.);
    let mut strip = |from: Pixels, to: Pixels, background: gpui_kit::Background| {
        let quad: PaintQuad = fill(
            Bounds::new(point(from, top), size(to - from, px(GLOW_HEIGHT))),
            white(),
        );
        window.paint_quad(PaintQuad { background, ..quad });
    };
    strip(
        middle - px(GLOW + GLOW_FADE),
        from,
        horizontal(clear, colors.under),
    );
    strip(from, to, colors.under.into());
    strip(
        to,
        middle + px(GLOW + GLOW_FADE),
        horizontal(colors.under, clear),
    );
}

/// How much of the shell the halo just outside the frame hides.
const HALO: f32 = 0.28;
/// How far on each side of the middle the line along the top keeps its color
/// and the glow under it is at its brightest, and over what distance beyond
/// that the glow fades out.
const GLOW: f32 = 110.;
const GLOW_FADE: f32 = 180.;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialog_keeps_its_size_until_the_window_is_too_small_for_it() {
        let size = |width: f32, height: f32| fit(size(px(width), px(height)));
        let (width, height) = (size(1826., 1009.).width, size(1826., 1009.).height);
        assert_eq!((width, height), (px(WIDTH), px(HEIGHT)));
        // A margin on every side is all the window gets to take from it.
        let small = size(900., 660.);
        assert_eq!(
            (small.width, small.height),
            (px(900. - MARGIN * 2.), px(660. - MARGIN * 2.))
        );
        // A window too small for any dialog leaves nothing, not less.
        assert_eq!(size(20., 10.).width, px(0.));
    }
}
