//! Synthetic file previews. These never decode a file or open an audio device.
use super::{widgets::ui, workbench::*, *};
use gpui_kit::{Div, Task, fill, point, relative, size};
use std::time::Duration;

const DURATION: f32 = 32.;
const RATES: [f32; 5] = [1., 1.25, 1.5, 2., 0.5];

#[derive(Default, Clone, Copy, PartialEq)]
enum Backing {
    #[default]
    Checker,
    Dark,
    Light,
}

#[derive(Default)]
pub(super) struct Media {
    backing: Backing,
    seconds: f32,
    rate: usize,
    volume: Option<f32>,
    mute: bool,
    // Selecting another document drops this task along with the previous view.
    clock: Option<Task<()>>,
}

impl Media {
    fn seek(&mut self, seconds: f32) {
        self.seconds = seconds.clamp(0., DURATION);
    }
    fn fraction(&self) -> f32 {
        self.seconds / DURATION
    }
    fn volume(&self) -> f32 {
        if self.mute {
            0.
        } else {
            self.volume.unwrap_or(0.8)
        }
    }
    fn next_speed(&mut self) {
        self.rate = (self.rate + 1) % RATES.len();
    }
    fn play_pause(&mut self, c: &mut Ctx) {
        self.play_for(DURATION, c);
    }
    fn play_for(&mut self, duration: f32, c: &mut Ctx) {
        if self.clock.take().is_some() {
            return;
        }
        if self.seconds >= duration {
            self.seconds = 0.;
        }
        self.clock = Some(c.spawn(async move |view, c| {
            let mut last = c.background_executor().now();
            loop {
                c.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let now = c.background_executor().now();
                let dt = now.saturating_duration_since(last).as_secs_f32();
                last = now;
                if !view
                    .update(c, |s, c| {
                        let visible = s.route == Route::Files;
                        let m = &mut s.ui.files.media;
                        if !visible || m.clock.is_none() {
                            m.clock = None;
                            return false;
                        }
                        m.seconds = (m.seconds + dt * RATES[m.rate]).min(duration);
                        c.notify();
                        if m.seconds >= duration {
                            m.clock = None;
                            return false;
                        }
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        }));
    }
}

fn label(s: &AppShell, words: [&'static str; 6]) -> &'static str {
    let index = match s.prefs.locale {
        Locale::ZhCn => 0,
        Locale::En => 1,
        Locale::ZhTw => 2,
        Locale::Ja => 3,
        Locale::Ko => 4,
        Locale::Es => 5,
    };
    words[index]
}

fn segment(
    id: &'static str,
    label: &'static str,
    selected: bool,
    c: &Ctx,
    f: impl Fn(&mut AppShell) + 'static,
) -> AnyElement {
    click(
        row()
            .h(ui(24.))
            .rounded(ui(5.))
            .px(ui(7.))
            .justify_center()
            .when(selected, |v| v.bg(c.theme().background))
            .child(
                surface_ink(
                    label,
                    11.5,
                    if selected {
                        c.theme().foreground
                    } else {
                        shell_colors(c).secondary_text
                    },
                )
                .whitespace_nowrap(),
            ),
        id,
        c,
        move |s, _, _| f(s),
    )
}

fn group(c: &Ctx) -> Div {
    row()
        .gap(ui(1.))
        .p(ui(2.))
        .rounded(ui(7.))
        .bg(shell_colors(c).kbd_fill)
        .flex_shrink_0()
}

pub(super) fn controls(s: &AppShell, name: &str, c: &Ctx) -> Option<Div> {
    let f = &s.ui.files;
    match name {
        "usage.csv" => Some(
            group(c)
                .child(segment(
                    "csv-table",
                    label(s, ["表格", "Table", "表格", "表", "표", "Tabla"]),
                    !f.raw,
                    c,
                    |s| s.ui.files.raw = false,
                ))
                .child(segment(
                    "raw",
                    label(s, ["源码", "Source", "原始碼", "ソース", "소스", "Código"]),
                    f.raw,
                    c,
                    |s| s.ui.files.raw = true,
                )),
        ),
        "mark.png" => Some(
            group(c)
                .child(segment(
                    "zoom-fit",
                    label(s, ["适应", "Fit", "適應", "全体", "맞춤", "Ajustar"]),
                    f.zoom == 0,
                    c,
                    |s| s.ui.files.zoom = 0,
                ))
                .child(segment("zoom-out", "1:1", f.zoom == 1, c, |s| {
                    s.ui.files.zoom = 1
                }))
                .child(segment("zoom-in", "2×", f.zoom == 2, c, |s| {
                    s.ui.files.zoom = 2
                })),
        ),
        "sample.wav" => Some(surface_caption(c, "WAV · 0:32").min_w_0().truncate()),
        "preview.pdf" => Some(surface_caption(c, "PDF · 609 B").min_w_0().truncate()),
        "motion.mp4" => Some(surface_caption(c, "MP4 · 3.5 KB").min_w_0().truncate()),
        _ => None,
    }
}

pub(super) fn preview(
    s: &AppShell,
    text: &str,
    name: &str,
    zoom: i32,
    raw: bool,
    c: &Ctx,
) -> Option<Div> {
    match name {
        "usage.csv" => Some(csv(s, text, raw, c)),
        "mark.png" => Some(image(s, zoom, c)),
        "sample.wav" => Some(audio(s, name, c)),
        "preview.pdf" => Some(pdf(s, text, c)),
        "motion.mp4" => Some(video(s, c)),
        _ => None,
    }
}

// UI fixtures only: the page and animation are drawn from known synthetic
// content. No external document reader, codec, subprocess, or file access.
fn pdf(s: &AppShell, text: &str, c: &Ctx) -> Div {
    let zoom = s.ui.files.zoom;
    let factor = 1. + zoom as f32 * 0.15;
    let (width, height) = (640., 294.);
    let sample_label = [
        "样例预览",
        "Sample preview",
        "樣例預覽",
        "サンプル",
        "샘플",
        "Muestra",
    ];
    col()
        .flex_1()
        .min_h_0()
        .child(
            row()
                .id("pdf-preview-toolbar")
                .test_support()
                .px(ui(13.))
                .gap(ui(6.))
                .h(ui(38.))
                .flex_shrink_0()
                .bg(shell_colors(c).kbd_fill)
                .child(surface_caption(c, label(s, sample_label)))
                .child(spacer())
                .child(segment("pdf-smaller", "−", false, c, |s| {
                    s.ui.files.zoom = (s.ui.files.zoom - 1).max(-3)
                }))
                .child(segment("pdf-larger", "+", false, c, |s| {
                    s.ui.files.zoom = (s.ui.files.zoom + 1).min(5)
                }))
                .child(segment("pdf-fit", "↔", zoom == 0, c, |s| {
                    s.ui.files.zoom = 0
                }))
                .child(surface_caption(c, "1 / 1").px(ui(6.)))
                .child(spacer()),
        )
        .child(
            col()
                .id("pdf-preview-area")
                .test_support()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .items_center()
                .p(ui(8.))
                .bg(if c.theme().is_dark() {
                    color(0x35363a)
                } else {
                    color(0xe4e4e4)
                })
                .child(
                    col()
                        .flex_shrink_0()
                        .w(ui(width * factor))
                        .max_w(relative(1.))
                        .h(ui(height * factor))
                        .pt(ui(94. * factor))
                        .items_center()
                        .px(ui(12.))
                        .shadow_sm()
                        .bg(color(0xffffff))
                        .child(surface_ink(text, 25. * factor, color(0x191919)).text_center()),
                ),
        )
}

fn video(s: &AppShell, c: &Ctx) -> Div {
    const SPAN: f32 = 3.;
    let m = &s.ui.files.media;
    let playing = m.clock.is_some();
    let progress = m.seconds / SPAN;
    col()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .gap(ui(12.))
        .child(
            col()
                .id("video-preview")
                .test_support()
                .w(ui(256.))
                .max_w(relative(1.))
                .rounded(ui(12.))
                .overflow_hidden()
                .bg(color(0xf1e8d7))
                .child(
                    div().relative().h(ui(90.)).child(
                        div()
                            .absolute()
                            .left(relative(0.045 + 0.69 * progress))
                            .top(ui(36.))
                            .size(ui(48.))
                            .bg(color(0x2c755c)),
                    ),
                )
                .child(
                    col().p(ui(6.)).bg(c.theme().background).child(
                        row()
                            .gap(ui(7.))
                            .child(surface_button(
                                "video-play",
                                if playing { "Ⅱ" } else { "▶" },
                                playing,
                                c,
                                |s, _, c| s.ui.files.media.play_for(SPAN, c),
                            ))
                            .child(surface_caption(
                                c,
                                format!("0:0{} / 0:03", m.seconds as u32),
                            )),
                    ),
                ),
        )
        .child(surface_caption(
            c,
            format!(
                "MP4 · motion.mp4 · 256×144 · 0:03 · {}",
                label(
                    s,
                    [
                        "样例预览",
                        "Sample preview",
                        "樣例預覽",
                        "サンプル",
                        "샘플",
                        "Muestra"
                    ]
                )
            ),
        ))
}

fn footer(c: &Ctx) -> Div {
    row()
        .px(ui(12.))
        .py(ui(6.))
        .flex_shrink_0()
        .gap(ui(8.))
        .border_t_1()
        .border_color(shell_colors(c).menu_rule)
}

// Quoting is lexical, not a split on commas: a quoted value can contain a
// comma, a line break, or a doubled quote.
fn csv_cells(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' if quoted || !started => {
                quoted = !quoted;
                started = true;
            }
            ',' if !quoted => {
                fields.push(std::mem::take(&mut field));
                started = false;
            }
            '\r' | '\n' if !quoted => {
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                fields.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut fields));
                started = false;
            }
            _ => {
                field.push(ch);
                started = true;
            }
        }
    }
    if started || !fields.is_empty() {
        fields.push(field);
        rows.push(fields);
    }
    rows
}

#[cfg(test)]
mod csv_tests {
    use super::*;

    #[test]
    fn parses_quoted_commas_escaped_quotes_and_newlines() {
        assert_eq!(
            csv_cells("agent,note\r\nA,\"alpha, beta\"\r\nB,\"a\"\"b\n2\"\nC,"),
            [
                ["agent", "note"],
                ["A", "alpha, beta"],
                ["B", "a\"b\n2"],
                ["C", ""],
            ]
        );
    }
}
fn csv(s: &AppShell, text: &str, raw: bool, c: &Ctx) -> Div {
    let colors = shell_colors(c);
    let records = csv_cells(text);
    let lines = if raw {
        text.lines().count()
    } else {
        records.len()
    };
    let mut view = col()
        .id("preview")
        .test_support()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .gap(ui(10.))
        .p(ui(16.));
    let rows = label(s, ["行", "rows", "行", "行", "행", "filas"]);
    if raw {
        view = view.children(text.lines().enumerate().map(|(n, line)| {
            row()
                .gap(ui(12.))
                .child(surface_caption(c, (n + 1).to_string()).w(ui(28.)))
                .child(
                    widgets::mono(line, 12., c.theme().foreground, c)
                        .min_w_0()
                        .whitespace_normal(),
                )
        }));
    } else {
        view = view
            .child(surface_caption(
                c,
                format!("{} {rows}", lines.saturating_sub(1)),
            ))
            .child(
                col()
                    .border_1()
                    .rounded(ui(8.))
                    .overflow_hidden()
                    .border_color(colors.menu_border)
                    .children(records.iter().enumerate().map(|(n, cells)| {
                        row()
                            .h(ui(34.))
                            .w_full()
                            .when(n == 0, |v| v.bg(colors.kbd_fill))
                            .when(n > 0, |v| v.border_t_1().border_color(colors.menu_rule))
                            .child(
                                surface_caption(
                                    c,
                                    if n == 0 {
                                        String::from("#")
                                    } else {
                                        n.to_string()
                                    },
                                )
                                .text_center()
                                .w(ui(32.)),
                            )
                            .children(cells.iter().map(|v| {
                                let cell = if n == 0 {
                                    surface_title(c, v, 12.)
                                } else {
                                    surface_ink(v, 12., c.theme().foreground)
                                };
                                row()
                                    .h_full()
                                    .flex_1()
                                    .min_w_0()
                                    .border_l_1()
                                    .border_color(colors.menu_rule)
                                    .px(ui(9.))
                                    .when(v.parse::<f64>().is_ok(), |a| a.justify_end())
                                    .child(cell.truncate())
                            }))
                    })),
            );
    }
    col()
        .flex_1()
        .min_h_0()
        .child(view)
        .child(footer(c).child(surface_caption(c, format!("CSV  ·  {lines} {rows}"))))
}

fn image(s: &AppShell, zoom: i32, c: &Ctx) -> Div {
    let bg = s.ui.files.media.backing;
    let scale = if zoom == 2 { 2. } else { 1. };
    let backing = match bg {
        Backing::Checker => 0xf8f8f8,
        Backing::Dark => 0x202125,
        Backing::Light => 0xffffff,
    };
    let tile = row()
        .relative()
        .w(px(80. * scale))
        .h(px(48. * scale))
        .bg(color(backing))
        .justify_center()
        .when(bg == Backing::Checker, |v| {
            v.child(
                canvas(
                    |_, _, _| {},
                    move |b, _, w, _| {
                        let unit = px(8.);
                        for y in 0..(6 * scale as usize) {
                            for x in ((y % 2)..(10 * scale as usize)).step_by(2) {
                                w.paint_quad(fill(
                                    Bounds::new(
                                        b.origin + point(px(x as f32 * 8.), px(y as f32 * 8.)),
                                        size(unit, unit),
                                    ),
                                    color(0xe1e2e4),
                                ));
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
        })
        .child(super::main_pane::glyph(7. * scale));
    let options = group(c)
        .child(segment(
            "image-checker",
            label(s, ["棋盘", "Checker", "棋盤", "市松", "격자", "Cuadrícula"]),
            bg == Backing::Checker,
            c,
            |s| s.ui.files.media.backing = Backing::Checker,
        ))
        .child(segment(
            "image-dark",
            label(s, ["深色", "Dark", "深色", "暗色", "어둡게", "Oscuro"]),
            bg == Backing::Dark,
            c,
            |s| s.ui.files.media.backing = Backing::Dark,
        ))
        .child(segment(
            "image-light",
            label(s, ["浅色", "Light", "淺色", "明色", "밝게", "Claro"]),
            bg == Backing::Light,
            c,
            |s| s.ui.files.media.backing = Backing::Light,
        ));
    let mode = match zoom {
        0 => label(
            s,
            [
                "适应视口",
                "Fit viewport",
                "適應視窗",
                "全体表示",
                "화면 맞춤",
                "Ajustar",
            ],
        ),
        1 => "1:1",
        _ => "2×",
    };
    let colors = shell_colors(c);
    col()
        .flex_1()
        .min_h_0()
        .child(
            col()
                .id("image-canvas")
                .test_support()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .items_center()
                .justify_center()
                .gap(ui(13.))
                .p(ui(10.))
                .overflow_y_scroll()
                .child(
                    div()
                        .id("image-preview")
                        .test_support()
                        .flex_shrink_0()
                        .p(ui(12.))
                        .bg(c.theme().popover)
                        .rounded(ui(12.))
                        .border_1()
                        .border_color(colors.menu_border)
                        .child(tile),
                )
                .child(
                    row()
                        .id("image-backing-options")
                        .test_support()
                        .flex_wrap()
                        .justify_center()
                        .flex_shrink_0()
                        .min_w_0()
                        .max_w(relative(1.))
                        .gap(ui(8.))
                        .child(options)
                        .child(
                            row()
                                .h(ui(29.))
                                .px(ui(10.))
                                .rounded_full()
                                .bg(c.theme().popover)
                                .border_1()
                                .border_color(colors.menu_border)
                                .child(surface_caption(c, format!("PNG  ·  80 × 48  ·  {mode}"))),
                        ),
                ),
        )
        .child(
            footer(c)
                .justify_end()
                .child(surface_caption(c, "PNG  ·  80 × 48")),
        )
}

// All timing, waveform data and volume are local preview state.
fn scrubber(s: &AppShell, volume: bool, c: &Ctx) -> AnyElement {
    let m = &s.ui.files.media;
    let value = if volume { m.volume() } else { m.fraction() };
    let span = Rc::new(Cell::new((0., 1.)));
    let set = {
        let span = span.clone();
        move |s: &mut AppShell, x: Pixels, c: &mut Ctx| {
            let (start, width) = span.get();
            let at = ((x.as_f32() - start) / width).clamp(0., 1.);
            let m = &mut s.ui.files.media;
            if volume {
                m.mute = false;
                m.volume = Some(at)
            } else {
                m.seek(at * DURATION)
            }
            c.stop_propagation();
            c.notify()
        }
    };
    let start = set.clone();
    row()
        .id(if volume {
            "audio-volume"
        } else {
            "audio-scrub"
        })
        .test_support()
        .when(volume, |v| v.w(ui(70.)))
        .when(!volume, |v| v.w_full())
        .relative()
        .h(ui(17.))
        .cursor_pointer()
        .child(
            canvas(
                move |b, _, _| span.set((b.origin.x.as_f32(), b.size.width.as_f32().max(1.))),
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(
            row()
                .h(ui(4.))
                .w_full()
                .rounded_full()
                .bg(shell_colors(c).menu_border)
                .child(
                    div()
                        .h_full()
                        .rounded_full()
                        .w(relative(value))
                        .bg(shell_colors(c).menu_accent),
                ),
        )
        .child(
            div()
                .absolute()
                .left(relative(value))
                .ml(ui(-4.))
                .size(ui(9.))
                .rounded_full()
                .bg(shell_colors(c).menu_accent),
        )
        .on_mouse_down(
            MouseButton::Left,
            c.listener(move |s, e: &MouseDownEvent, _, c| start(s, e.position.x, c)),
        )
        .on_mouse_move(c.listener(move |s, e: &MouseMoveEvent, _, c| {
            if e.pressed_button == Some(MouseButton::Left) {
                set(s, e.position.x, c)
            }
        }))
        .into_any_element()
}

fn audio(s: &AppShell, name: &str, c: &Ctx) -> Div {
    let m = &s.ui.files.media;
    let colors = shell_colors(c);
    let playing = m.clock.is_some();
    let head = row()
        .gap(ui(14.))
        .child(
            row()
                .justify_center()
                .size(ui(56.))
                .rounded(ui(13.))
                .bg(colors.menu_hover_fill)
                .child(surface_ink("♫", 26., colors.menu_accent)),
        )
        .child(
            col()
                .gap(ui(4.))
                .min_w_0()
                .child(surface_title(c, name, 16.).truncate())
                .child(surface_caption(c, "WAV  ·  0:32").truncate()),
        );
    let bars = row()
        .gap(px(1.5))
        .w_full()
        .h(ui(50.))
        .children((0..72).map(|n| {
            let height = 6. + ((n * 71 + n * n * 11) % 39) as f32;
            let fill = if (n as f32) < m.fraction() * 72. {
                colors.menu_accent
            } else {
                colors.secondary_text.opacity(0.38)
            };
            div()
                .flex_1()
                .min_w_0()
                .rounded_full()
                .h(ui(height))
                .bg(fill)
        }));
    let time = row()
        .justify_between()
        .child(surface_caption(c, format!("0:{:02}", m.seconds as usize)))
        .child(surface_caption(c, "0:32"));
    let controls = row()
        .gap(ui(5.))
        .flex_wrap()
        .child(surface_button(
            "audio-back",
            "−10s",
            false,
            c,
            |s, _, _| {
                let m = &mut s.ui.files.media;
                m.seek(m.seconds - 10.)
            },
        ))
        .child(surface_button(
            "audio-play",
            if playing { "Ⅱ" } else { "▶" },
            playing,
            c,
            |s, _, c| s.ui.files.media.play_pause(c),
        ))
        .child(surface_button(
            "audio-forward",
            "+10s",
            false,
            c,
            |s, _, _| {
                let m = &mut s.ui.files.media;
                m.seek(m.seconds + 10.)
            },
        ))
        .child(surface_button(
            "audio-rate",
            format!("{}×", RATES[m.rate]),
            false,
            c,
            |s, _, _| s.ui.files.media.next_speed(),
        ))
        .child(spacer())
        .child(
            row()
                .gap(ui(7.))
                .child(click(
                    surface_ink(
                        if m.volume() == 0. { "🔇" } else { "🔊" },
                        13.,
                        c.theme().foreground,
                    )
                    .p(ui(5.)),
                    "audio-mute",
                    c,
                    |s, _, _| {
                        let m = &mut s.ui.files.media;
                        if m.volume() == 0. {
                            m.mute = false;
                            if m.volume() == 0. {
                                m.volume = None;
                            }
                        } else {
                            m.mute = true;
                        }
                    },
                ))
                .child(scrubber(s, true, c)),
        );
    let card = col()
        .id("audio-preview")
        .test_support()
        .w_full()
        .max_w(ui(540.))
        .min_h(ui(282.))
        .flex_shrink_0()
        .rounded(ui(16.))
        .border_1()
        .border_color(colors.menu_border)
        .bg(c.theme().background)
        .p(ui(22.))
        .gap(ui(13.))
        .justify_between()
        .child(head)
        .child(bars)
        .child(col().child(scrubber(s, false, c)).child(time))
        .child(controls);
    col().flex_1().min_h_0().child(
        col()
            .id("media-scroll")
            .test_support()
            .overflow_y_scroll()
            .size_full()
            .items_center()
            .p(ui(16.))
            .child(spacer())
            .child(card)
            .child(spacer()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_fixture_clamps_ten_second_skips_and_preserves_volume() {
        let mut m = Media::default();
        m.seek(m.seconds - 10.);
        assert_eq!(m.fraction(), 0.);
        m.seek(DURATION - 1.);
        m.seek(m.seconds + 10.);
        assert_eq!(m.fraction(), 1.);
        let saved = m.volume();
        m.mute = true;
        assert_eq!(m.volume(), 0.);
        m.mute = false;
        assert_eq!(m.volume(), saved);
        for _ in RATES {
            m.next_speed();
        }
        assert_eq!(RATES[m.rate], 1.);
    }
}
