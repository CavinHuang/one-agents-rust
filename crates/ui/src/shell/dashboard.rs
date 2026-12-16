//! Sample usage ledger. Cards, charts, filters and drill-downs all use the same rows.
use super::{workbench::*, *};
use crate::shell::widgets::ui;
use gpui_kit::{Div, Focusable as _, ScrollHandle, point, relative, rgb, rgba};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Dashboard {
    period: usize,
    metric: usize,
    group: usize,
    detail: usize,
    filters: [usize; 3],
    menu: Option<usize>,
    day: Option<usize>,
    expanded: Option<usize>,
    search: Option<Field>,
    by_size: bool,
    limit: usize,
    scroll: ScrollHandle,
    refresh: usize,
    progress: usize,
    narrow: bool,
}
const AGENTS: [&str; 3] = ["Codex", "Antigravity", "Claude Code"];
const MODELS: [&str; 6] = [
    "gpt-6.2",
    "gpt-6.1",
    "Gemini 4 Neon",
    "Gemini Pro",
    "Opus",
    "Sonnet",
];
const PROJECTS: [&str; 6] = [
    "acme-api",
    "lume",
    "console",
    "docs",
    "web-client",
    "lume-rs",
];
const ACCOUNTS: [&str; 2] = ["Personal", "Work"];
const COLORS: [u32; 6] = [0xc6a4fa, 0xfcfc87, 0xff986d, 0x83bff8, 0x93efd5, 0x54da86];
const PERIOD: [usize; 6] = [365, 1, 1, 7, 30, 365];

#[derive(Clone, Copy, Default)]
struct Totals {
    tokens: f64,
    cost: f64,
    count: usize,
}
impl Totals {
    fn add(&mut self, v: Self) {
        self.tokens += v.tokens;
        self.cost += v.cost;
        self.count += v.count
    }
    fn metric(self, m: usize) -> f64 {
        match m {
            0 => self.tokens,
            1 => self.cost,
            _ => self.count as f64,
        }
    }
}
#[derive(Clone, Copy)]
struct Record {
    age: usize,
    hour: usize,
    agent: usize,
    model: usize,
    project: usize,
    account: usize,
    usage: Totals,
}
fn ledger() -> impl Iterator<Item = Record> {
    (0..481usize).map(|i| {
        let agent = match i % 10 {
            0 | 1 => 1,
            2 => 2,
            _ => 0,
        };
        let tokens = ((i * 83 % 163 + 1) as f64).powi(2) * [0.002, 0.00055, 0.00002][agent];
        Record {
            age: if i < 40 { i / 4 } else { 176 + i * 71 % 122 },
            hour: i * 11 % 24,
            agent,
            model: agent * 2 + i / 7 % 2,
            project: if i % 3 == 0 { (i / 3) % 6 } else { 0 },
            account: i / 5 % 2,
            usage: Totals {
                tokens,
                cost: tokens * [0.61, 0.28, 1.07][agent],
                count: 1,
            },
        }
    })
}
fn date(age: usize) -> String {
    let mut day = 344isize - age as isize;
    let year = if day <= 0 {
        day += 365;
        2025
    } else {
        2026
    };
    for (m, n) in [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        .into_iter()
        .enumerate()
    {
        if day <= n {
            return format!("{year}-{:02}-{day:02}", m + 1);
        }
        day -= n;
    }
    unreachable!()
}
fn amount(m: f64) -> String {
    if m >= 1000. {
        format!("{:.2} B", m / 1000.)
    } else if m < 1. {
        format!("{:.0} K", m * 1000.)
    } else {
        format!("{m:.1} M")
    }
}
impl Dashboard {
    pub(super) fn searching(&self, w: &Window, c: &App) -> bool {
        self.search
            .as_ref()
            .is_some_and(|f| f.input.read(c).focus_handle(c).is_focused(w))
    }
    pub(super) fn refresh_language(&self, w: &mut Window, c: &mut Ctx) {
        if let Some(field) = &self.search {
            field.set_hint("ui.search_sessions_projects_or_models", w, c)
        }
    }
    fn range(&mut self, i: usize) {
        self.period = i;
        self.day = None;
        self.menu = None;
        self.expanded = None;
    }
    fn records(&self) -> Vec<Record> {
        ledger()
            .take(if self.progress > 0 {
                481 * self.progress / 100
            } else {
                481
            })
            .filter(|r| {
                [r.agent, r.project, r.account]
                    .into_iter()
                    .zip(self.filters)
                    .all(|(v, f)| f == 0 || v + 1 == f)
            })
            .collect()
    }
    fn select(&mut self, age: usize) {
        self.day = (self.day != Some(age)).then_some(age);
        self.expanded = None;
        self.menu = None;
    }
}
impl AppShell {
    pub(super) fn dashboard_key(&mut self, key: &str, c: &mut Ctx) {
        let d = &mut self.ui.dashboard;
        match key {
            "1" | "2" | "3" | "4" | "5" | "6" => d.range(key.parse::<usize>().unwrap() - 1),
            "t" => d.metric = 0,
            "c" => d.metric = 1,
            "s" => d.metric = 2,
            "r" => {
                d.refresh += 1;
                d.menu = None;
                d.progress = 32;
                let generation = d.refresh;
                c.spawn(async move |this, c| {
                    let started = c.background_executor().now();
                    for (ms, percent) in [(160, 57), (430, 81), (670, 95), (850, 0)] {
                        let due = started + std::time::Duration::from_millis(ms);
                        c.background_executor()
                            .timer(due.saturating_duration_since(c.background_executor().now()))
                            .await;
                        if !this
                            .update(c, |s, c| {
                                if s.ui.dashboard.refresh != generation {
                                    return false;
                                }
                                s.ui.dashboard.progress = percent;
                                c.notify();
                                true
                            })
                            .unwrap_or(false)
                        {
                            break;
                        }
                    }
                })
                .detach();
            }
            _ => return,
        }
        c.notify()
    }
}
pub(super) fn render(s: &mut AppShell, width: f32, w: &mut Window, c: &mut Ctx) -> AnyElement {
    let d = &mut s.ui.dashboard;
    if d.search.is_none() {
        d.search = Some(Field::new(
            "",
            tr("ui.search_sessions_projects_or_models"),
            false,
            w,
            c,
            |_, _, _| {},
        ))
    }
    let records = d.records();
    let mut annual = [Totals::default(); 365];
    let mut periods = vec![
        Totals::default();
        if d.day.is_some() || d.period == 1 || d.period == 2 {
            24
        } else {
            PERIOD[d.period]
        }
    ];
    let hourly = periods.len() == 24;
    let mut total = Totals::default();
    let mut groups = BTreeMap::new();
    let mut rows = vec![];
    for r in records {
        annual[r.age].add(r.usage);
        if !d.day.map_or_else(
            || {
                if d.period == 2 {
                    r.age == 1
                } else {
                    r.age < PERIOD[d.period]
                }
            },
            |age| age == r.age,
        ) {
            continue;
        }
        total.add(r.usage);
        let idx = if hourly {
            r.hour
        } else {
            periods.len() - 1 - r.age
        };
        periods[idx].add(r.usage);
        let name = match d.group {
            0 => AGENTS[r.agent],
            1 => MODELS[r.model],
            _ => PROJECTS[r.project],
        };
        groups.entry(name).or_insert(Totals::default()).add(r.usage);
        rows.push(r);
    }
    let small = width < 960.;
    d.narrow = small;
    let pad = if small { 16. } else { 32. };
    let mut content = col()
        .w_full()
        .px(px(pad))
        .pt(ui(24.))
        .pb(ui(40.))
        .gap(ui(20.))
        .child(toolbar(d, total, c))
        .child(metrics(total, small, c))
        .child(heatmap(d, &annual, c));
    let pair = || {
        if small {
            col().gap(ui(19.))
        } else {
            div().flex().gap(ui(19.))
        }
    };
    content = content
        .child(
            pair()
                .child(chart(d, &periods, hourly, c))
                .child(breakdown(d, groups, c)),
        )
        .child(pair().child(composition(total)).child(quota(&s.data.quota)))
        .child(detail(d, rows, c));
    div()
        .id("dashboard")
        .test_support()
        .size_full()
        .overflow_y_scroll()
        .track_scroll(&d.scroll)
        .when(d.progress > 0, |el| {
            el.child(
                bar(d.progress as f32 / 100., 0xcca9ff, 2.)
                    .id("dashboard-sync")
                    .test_support(),
            )
        })
        .child(content)
        .into_any_element()
}
fn toolbar(d: &Dashboard, total: Totals, c: &Ctx) -> Div {
    let options: [&[&str]; 3] = [&AGENTS, &PROJECTS, &ACCOUNTS];
    let all = [
        tr("ui.all_agents"),
        tr("ui.all_projects"),
        tr("ui.all_accounts"),
    ];
    let periods = [
        tr("ui.overview"),
        tr("ui.today"),
        tr("ui.yesterday"),
        tr("dashboard.week"),
        tr("dashboard.month"),
        tr("ui.year"),
    ];
    let title = if let Some(age) = d.day {
        date(age)
    } else {
        periods[d.period].to_string()
    };
    col()
        .gap(ui(15.))
        .child(
            row()
                .h(ui(32.))
                .gap(ui(14.))
                .child(bold("Dashboard.", 23.))
                .child(
                    muted(if d.progress > 0 {
                        format!("●  {} {}%", tr("dashboard.syncing"), d.progress)
                    } else {
                        format!(
                            "●  {} {}  ·  {}  ·  22:54:{:02}",
                            total.count,
                            tr("units.sessions_short"),
                            tr("ui.sample"),
                            (10 + d.refresh) % 60
                        )
                    })
                    .px(ui(10.))
                    .py(ui(3.))
                    .rounded_full()
                    .bg(rgba(0xffffff08)),
                )
                .child(spacer())
                .child(button(
                    "coverage",
                    tr("extra.coverage"),
                    false,
                    c,
                    |s, w, c| s.show(Panel::Pricing, w, c),
                ))
                .child(button(
                    "usage-refresh",
                    tr("ui.refresh"),
                    false,
                    c,
                    |s, _, c| s.dashboard_key("r", c),
                )),
        )
        .child(
            row()
                .flex_wrap()
                .gap(ui(5.))
                .border_b_1()
                .border_color(rgba(0xffffff19))
                .pb(ui(5.))
                .children(periods.iter().enumerate().map(|(i, name)| {
                    click(
                        row()
                            .h(ui(32.))
                            .px(ui(6.))
                            .when(d.period == i && d.day.is_none(), |v| {
                                v.border_b_2().border_color(rgb(0xc8aaff))
                            })
                            .child(txt(
                                *name,
                                13.,
                                if d.period == i { 0xffffff } else { 0xb8bac7 },
                            )),
                        ("period", i),
                        c,
                        move |s, _, _| s.ui.dashboard.range(i),
                    )
                }))
                .child(spacer())
                .children((0..3).map(|i| {
                    let f = d.filters[i];
                    button(
                        ("usage-filter", i),
                        format!("{}  ﹀", if f == 0 { all[i] } else { options[i][f - 1] }),
                        d.menu == Some(i) || f > 0,
                        c,
                        move |s, _, _| {
                            let d = &mut s.ui.dashboard;
                            d.menu = (d.menu != Some(i)).then_some(i)
                        },
                    )
                })),
        )
        .when_some(d.menu, |v, i| {
            v.child(
                row().gap(ui(4.)).justify_end().flex_wrap().children(
                    std::iter::once(all[i])
                        .chain(options[i].iter().copied())
                        .enumerate()
                        .map(|(j, name)| {
                            button(
                                ("filter-option", j),
                                name,
                                d.filters[i] == j,
                                c,
                                move |s, _, _| {
                                    let d = &mut s.ui.dashboard;
                                    d.menu = None;
                                    d.filters[i] = j;
                                    d.expanded = None;
                                },
                            )
                        }),
                ),
            )
        })
        .child(
            row()
                .h(ui(22.))
                .gap(ui(10.))
                .child(muted(format!("{title}  ·  2026-12-10   ·   UTC+08:00")))
                .when(d.day.is_some() || d.filters != [0; 3], |v| {
                    v.child(button(
                        "reset-filters",
                        tr("ui.reset"),
                        false,
                        c,
                        |s, _, _| {
                            let d = &mut s.ui.dashboard;
                            d.filters = [0; 3];
                            d.range(0)
                        },
                    ))
                })
                .child(spacer())
                .child(muted(tr("dashboard.shortcuts")).truncate()),
        )
}
fn metrics(t: Totals, small: bool, c: &Ctx) -> Div {
    let data = [
        (
            tr("ui.total_tokens"),
            amount(t.tokens),
            format!(
                "In {:.1}M  ·  Out {:.1}M",
                t.tokens * 0.057,
                t.tokens * 0.003
            ),
        ),
        (
            tr("ui.estimated_api_cost"),
            format!("≈ $ {:.2}", t.cost),
            tr("ui.estimate_only").into(),
        ),
        (
            tr("ui.active_sessions_action"),
            t.count.to_string(),
            format!("{} req", t.count * 90),
        ),
        (
            tr("ui.input_cache_hits"),
            if t.count == 0 { "—" } else { "94.3 %" }.into(),
            tr("ui.cached_eligible_input").into(),
        ),
    ];
    row()
        .border_y_1()
        .border_color(rgba(0xffffff19))
        .h(ui(150.))
        .children(
            data.into_iter()
                .enumerate()
                .map(|(i, (name, value, note))| {
                    let card =
                        col()
                            .flex_1()
                            .min_w_0()
                            .justify_between()
                            .h_full()
                            .py(ui(16.))
                            .px(px(if small { 7. } else { 16. }))
                            .when(i > 0, |v| v.border_l_1().border_color(rgba(0xffffff17)))
                            .child(muted(name).truncate())
                            .child(
                                txt(
                                    value,
                                    if small {
                                        19.
                                    } else if i == 1 {
                                        26.
                                    } else {
                                        31.
                                    },
                                    if i == 1 { 0xffad75 } else { 0xfafafa },
                                )
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .truncate(),
                            )
                            .when(i == 0, |v| {
                                v.child(row().items_end().gap(ui(2.)).h(ui(14.)).children(
                                    (0..24).map(|j| {
                                        div()
                                            .flex_1()
                                            .h(px(if t.count == 0 {
                                                0.
                                            } else {
                                                2. + (j * j * 3 % 13) as f32
                                            }))
                                            .bg(rgb(0xb69cd7))
                                    }),
                                ))
                            })
                            .when(i == 3, |v| {
                                v.child(bar(if t.count > 0 { 0.943 } else { 0. }, 0xa0caf8, 5.))
                            })
                            .child(muted(note).truncate());
                    if i < 3 {
                        click(card, ("metric-card", i), c, move |s, _, _| {
                            s.ui.dashboard.metric = i
                        })
                    } else {
                        card.into_any_element()
                    }
                }),
        )
}
fn heatmap(d: &Dashboard, year: &[Totals], c: &Ctx) -> Div {
    let colors = [0x313340, 0x40475b, 0x515f76, 0x7189a9, 0xa5cefc];
    frame()
        .p(ui(20.))
        .gap(ui(6.))
        .child(
            row()
                .gap(ui(8.))
                .child(bold(tr("ui.daily_activity"), 14.))
                .child(muted(tr("ui.select_a_date_for_hourly_usage")))
                .child(spacer())
                .child(muted(tr("ui.less")))
                .children(colors.map(|v| div().size(ui(10.)).rounded(ui(2.)).bg(rgb(v))))
                .child(muted(tr("ui.more"))),
        )
        .child(
            row().ml(ui(30.)).justify_between().children(
                "Dec Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec"
                    .split_whitespace()
                    .map(muted),
            ),
        )
        .child(
            col()
                .gap(ui(3.))
                .children("SMTWTFS".chars().enumerate().map(|(y, ch)| {
                    row()
                        .gap(ui(3.))
                        .h(ui(13.))
                        .child(txt(ch.to_string(), 10., 0xacafbd).w(px(25.)))
                        .children((0..53).map(|x| {
                            let cell = div().flex_1().h_full().rounded(ui(2.));
                            let Some(age) = 368usize.checked_sub(x * 7 + y).filter(|i| *i < 365)
                            else {
                                return cell.into_any_element();
                            };
                            let t = year[age];
                            let level = if t.count == 0 {
                                0
                            } else {
                                1 + (t.tokens / 26.).min(3.) as usize
                            };
                            interactive(
                                cell.bg(rgb(colors[level])).when(d.day == Some(age), |el| {
                                    el.border_1().border_color(rgb(0xffffff))
                                }),
                                ("heat", age),
                                c,
                                Some(format!(
                                    "{}   ·   {}   ·   ${:.2}   ·   {} {}",
                                    date(age),
                                    amount(t.tokens),
                                    t.cost,
                                    t.count,
                                    tr("units.sessions")
                                )),
                                move |s, _, _| s.ui.dashboard.select(age),
                            )
                        }))
                })),
        )
}
fn bar(frac: f32, hex: u32, h: f32) -> Div {
    div()
        .w_full()
        .h(px(h))
        .rounded_full()
        .bg(rgb(0x3d3e50))
        .child(
            div()
                .h_full()
                .w(relative(frac.clamp(0., 1.)))
                .rounded_full()
                .bg(rgb(hex)),
        )
}
fn chart(d: &Dashboard, periods: &[Totals], hourly: bool, c: &Ctx) -> Div {
    let max = periods
        .iter()
        .map(|v| v.metric(d.metric))
        .fold(1., f64::max);
    let values = periods
        .iter()
        .enumerate()
        .filter(|(_, t)| hourly || periods.len() < 100 || t.count > 0);
    frame()
        .flex_grow(1.)
        .flex_basis(relative(0.57))
        .min_w_0()
        .p(ui(20.))
        .h(ui(364.))
        .gap(ui(14.))
        .child(
            row()
                .flex_wrap()
                .gap(ui(4.))
                .child(
                    col()
                        .child(bold(
                            if hourly {
                                tr("ui.hourly_usage")
                            } else {
                                tr("ui.daily_usage")
                            },
                            14.,
                        ))
                        .child(muted(tr("ui.select_a_bar_for_details"))),
                )
                .child(spacer())
                .children(
                    ["Tokens", tr("ui.cost"), tr("dashboard.sessions")]
                        .into_iter()
                        .enumerate()
                        .map(|(i, v)| {
                            button(("metric", i), v, d.metric == i, c, move |s, _, _| {
                                s.ui.dashboard.metric = i
                            })
                        }),
                )
                .child(button(
                    "composition-link",
                    tr("ui.token_mix"),
                    false,
                    c,
                    |s, _, _| {
                        s.ui.dashboard.scroll.set_offset(point(
                            px(0.),
                            px(if s.ui.dashboard.narrow { -1300. } else { -650. }),
                        ))
                    },
                )),
        )
        .child(
            row()
                .flex_1()
                .min_h_0()
                .gap(ui(8.))
                .child(
                    col().h_full().justify_between().children(
                        (0..4)
                            .rev()
                            .map(|i| muted(format!("{:.1}", max * i as f64 / 3.))),
                    ),
                )
                .child(
                    row()
                        .flex_1()
                        .items_end()
                        .h_full()
                        .children(values.map(|(i, t)| {
                            let frac = (t.metric(d.metric) / max) as f32;
                            let age = periods.len() - 1 - i;
                            let detail = format!(
                                "{}   ·   {}   ·   ${:.2}   ·   {} {}",
                                if hourly {
                                    format!("{i:02}:00")
                                } else {
                                    date(age)
                                },
                                amount(t.tokens),
                                t.cost,
                                t.count,
                                tr("units.sessions")
                            );
                            interactive(
                                div().flex().items_end().h_full().flex_1().pr(ui(1.)).child(
                                    div()
                                        .w_full()
                                        .h(relative(frac))
                                        .bg(rgb(0x8b79aa))
                                        .border_b_2()
                                        .border_color(rgb(0xd0affd)),
                                ),
                                ("usage-bar", i),
                                c,
                                Some(detail.clone()),
                                move |s, _, c| {
                                    if hourly {
                                        s.notice(detail.clone(), c)
                                    } else {
                                        s.ui.dashboard.select(age)
                                    }
                                },
                            )
                        })),
                ),
        )
}
fn breakdown(d: &Dashboard, groups: BTreeMap<&str, Totals>, c: &Ctx) -> Div {
    let mut groups = groups.into_iter().collect::<Vec<_>>();
    groups.sort_by(|a, b| b.1.tokens.total_cmp(&a.1.tokens));
    let peak = groups.first().map_or(1., |r| r.1.tokens);
    frame()
        .flex_grow(1.)
        .flex_basis(relative(0.41))
        .min_w_0()
        .h(ui(364.))
        .p(ui(20.))
        .gap(ui(14.))
        .child(
            row()
                .gap(ui(3.))
                .children(
                    [tr("ui.agents"), tr("dashboard.by_model"), tr("ui.projects")]
                        .into_iter()
                        .enumerate()
                        .map(|(i, label)| {
                            button(("group", i), label, d.group == i, c, move |s, _, _| {
                                s.ui.dashboard.group = i
                            })
                        }),
                )
                .child(spacer())
                .child(click(
                    txt(tr("dashboard.view_models"), 11., 0xc9a7f8),
                    "models-link",
                    c,
                    |s, _, _| {
                        let d = &mut s.ui.dashboard;
                        d.detail = 1;
                        d.scroll
                            .set_offset(point(px(0.), px(if d.narrow { -1810. } else { -1210. })))
                    },
                )),
        )
        .children(groups.into_iter().enumerate().map(|(i, (name, v))| {
            col()
                .gap(ui(6.))
                .child(
                    row()
                        .child(txt(format!("◈  {name}"), 12.5, 0xeaeaf4))
                        .child(spacer())
                        .child(muted(format!("{}  ·  ${:.2}", amount(v.tokens), v.cost))),
                )
                .child(bar((v.tokens / peak) as f32, COLORS[i], 5.))
        }))
}
fn composition(t: Totals) -> Div {
    frame()
        .flex_1()
        .p(ui(20.))
        .gap(ui(13.))
        .child(
            row()
                .child(bold(tr("ui.token_mix"), 14.))
                .child(spacer())
                .child(muted(format!("{}   94.3%", tr("dashboard.cache")))),
        )
        .child(bar(0.057, 0xcaa6fa, 14.).bg(rgb(0x7d6998)))
        .children(
            [
                tr("ui.input"),
                tr("ui.cache_read"),
                tr("ui.cache_write"),
                tr("ui.output"),
                tr("ui.other"),
            ]
            .into_iter()
            .zip([5.7, 94., 0., 0.3, 0.])
            .enumerate()
            .map(|(i, (name, p))| {
                row()
                    .gap(ui(9.))
                    .child(div().size(ui(9.)).rounded(ui(2.)).bg(rgb(COLORS[i])))
                    .child(muted(name))
                    .child(spacer())
                    .child(muted(format!(
                        "{}   ({p:.1}%)",
                        amount(t.tokens * p / 100.)
                    )))
            }),
        )
}
fn quota(q: &placeholder::Quota) -> Div {
    frame()
        .flex_1()
        .p(ui(20.))
        .gap(ui(18.))
        .child(
            row()
                .child(bold(tr("ui.account_quota"), 14.))
                .child(spacer())
                .child(muted(tr("ui.current_snapshot"))),
        )
        .children(
            [
                ("3p-5h", Some(100)),
                ("3p-weekly", Some(100)),
                ("gemini-weekly", q.remaining_percent),
            ]
            .map(|(name, left)| {
                let used = 100 - left.unwrap_or(100);
                col()
                    .gap(ui(6.))
                    .child(
                        row()
                            .child(bold(name, 12.))
                            .child(spacer())
                            .child(muted(format!(
                                "{} {}",
                                tr("ui.left"),
                                left.map_or("—".into(), |v| format!("{v}%"))
                            ))),
                    )
                    .child(bar(used as f32 / 100., 0xfffb87, 7.))
                    .child(muted(format!(
                        "{} {used}%    ·    {}",
                        tr("ui.used"),
                        if used > 0 { &q.resets_at } else { "—" }
                    )))
            }),
        )
}
fn detail(d: &Dashboard, records: Vec<Record>, c: &Ctx) -> Div {
    let search = d.search.as_ref().unwrap();
    let query = search.text(c).to_lowercase();
    let mut groups = BTreeMap::new();
    for (i, r) in records.iter().enumerate() {
        let name = format!(
            "{}  ·  {}    {}  ·  {}",
            AGENTS[r.agent],
            MODELS[r.model],
            PROJECTS[r.project],
            ["CLI", "IDE", "Desktop"][(r.age + r.hour + r.agent) % 3]
        );
        let day = date(r.age);
        if !format!("{name} {day}").to_lowercase().contains(&query) {
            continue;
        }
        let key = match d.detail {
            0 => format!("{day} {:02}:00  #{i}", r.hour),
            1 => MODELS[r.model].to_string(),
            _ => day,
        };
        let (v, _) = groups.entry(key).or_insert((Totals::default(), name));
        v.add(r.usage);
    }
    let mut list = groups.into_iter().collect::<Vec<_>>();
    if d.by_size {
        list.sort_by(|a, b| b.1.0.tokens.total_cmp(&a.1.0.tokens))
    } else {
        list.reverse()
    }
    let count = list.len();
    frame()
        .p(ui(20.))
        .gap(ui(10.))
        .child(
            row()
                .gap(ui(6.))
                .flex_wrap()
                .children(
                    [tr("ui.sessions"), tr("ui.models"), tr("ui.days")]
                        .into_iter()
                        .enumerate()
                        .map(|(i, text)| {
                            button(("detail", i), text, d.detail == i, c, move |s, _, _| {
                                let d = &mut s.ui.dashboard;
                                d.detail = i;
                                d.expanded = None
                            })
                        }),
                )
                .child(muted(count.to_string()))
                .child(spacer())
                .child(
                    frame()
                        .w(px(210.))
                        .px(ui(9.))
                        .child(search.render().cleanable(true)),
                )
                .child(button(
                    "usage-sort",
                    if d.by_size {
                        "↓ Tokens"
                    } else {
                        tr("ui.recent")
                    },
                    false,
                    c,
                    |s, _, _| {
                        let d = &mut s.ui.dashboard;
                        d.by_size = !d.by_size;
                        d.expanded = None
                    },
                )),
        )
        .when(count == 0, |v| {
            v.child(muted(tr("ui.no_matching_records"))).child(button(
                "empty-reset",
                tr("extra.reset"),
                false,
                c,
                |s, _, _| s.ui.dashboard = Default::default(),
            ))
        })
        .children(
            list.into_iter()
                .take(12 + d.limit)
                .enumerate()
                .map(|(i, (key, (v, name)))| {
                    let open = d.expanded == Some(i);
                    let item = col()
                        .py(ui(14.))
                        .gap(ui(6.))
                        .border_t_1()
                        .border_color(rgba(0xffffff14))
                        .child(
                            row()
                                .gap(ui(10.))
                                .child(txt(if open { "⌄" } else { "›" }, 15., 0xcfb4fa))
                                .child(bold(if d.detail == 0 { name } else { key.clone() }, 13.))
                                .child(spacer())
                                .child(bold(amount(v.tokens), 13.))
                                .child(txt(format!("${:.3}", v.cost), 12., 0xffac7e)),
                        )
                        .child(muted(format!("      {key}    ·    {} req", v.count * 90)))
                        .when(open, |el| {
                            el.child(muted(format!(
                                "      {} {}   ·   {} {}   ·   {} {}",
                                tr("ui.input"),
                                amount(v.tokens * 0.057),
                                tr("dashboard.cache"),
                                amount(v.tokens * 0.94),
                                tr("ui.output"),
                                amount(v.tokens * 0.003)
                            )))
                        });
                    click(item, ("record", i), c, move |s, _, _| {
                        s.ui.dashboard.expanded = (!open).then_some(i)
                    })
                }),
        )
        .when(count > 12 + d.limit, |el| {
            el.child(button(
                "more-usage",
                tr("ui.load_more"),
                false,
                c,
                |s, _, _| s.ui.dashboard.limit += 24,
            ))
        })
}
