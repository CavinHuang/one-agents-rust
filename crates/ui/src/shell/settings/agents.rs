//! Compact sample detector status and the actions available for installed tools.
use super::{Settings, SettingsEvent, controls, local};
use crate::{
    placeholder::{Agent, DETECTED_AT, Detection, TOOL_SLOTS},
    shell::{
        widgets::{agent_mark, ui},
        workbench::tr,
    },
    theme::settings_colors,
};
use gpui_kit::base::ObservedElement;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, Stateful, TestSupportExt as _, assets::IconName, div,
    prelude::*,
};
use rust_i18n::t;

fn counts(agents: &[(Agent, Detection)], synced: &[bool; TOOL_SLOTS]) -> (usize, usize) {
    agents
        .iter()
        .zip(synced)
        .filter(|((_, found), _)| matches!(found, Detection::Installed { .. }))
        .fold((0, 0), |(ready, pending), (_, ready_now)| {
            if *ready_now {
                (ready + 1, pending)
            } else {
                (ready, pending + 1)
            }
        })
}

/// Connected and installed counts for the number beside the Settings tab.
pub(super) fn tally(agents: &[(Agent, Detection)], synced: &[bool; TOOL_SLOTS]) -> String {
    let (ready, pending) = counts(agents, synced);
    format!("{ready}/{}", ready + pending)
}

pub(super) fn render(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let colors = settings_colors(cx);
    let (ready, pending) = counts(&settings.agents, &settings.synced);
    let summary = match super::Locale::current() {
        super::Locale::ZhCn => format!("已同步 {ready} 个 · {pending} 个待处理"),
        super::Locale::ZhTw => format!("已同步 {ready} 個 · {pending} 個待處理"),
        super::Locale::Ja => format!("{ready} 件同期済み · {pending} 件保留中"),
        super::Locale::Ko => format!("{ready}개 동기화됨 · {pending}개 대기 중"),
        super::Locale::Es => format!("{ready} sincronizados · {pending} pendientes"),
        super::Locale::En => format!("{ready} synced · {pending} pending"),
    };
    let recheck = local([
        "重新检测",
        "Detect again",
        "重新偵測",
        "再検出",
        "다시 감지",
        "Volver a detectar",
    ]);
    let backups = local([
        "查看修改与备份",
        "View changes and backups",
        "查看修改與備份",
        "変更とバックアップを表示",
        "변경 내용 및 백업 보기",
        "Ver cambios y copias de seguridad",
    ]);

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(ui(9.))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(ui(8.))
                .h(ui(28.))
                .child(
                    div()
                        .id("settings-agents-status")
                        .test_support()
                        .aria_label(summary.clone())
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(controls::line(
                            &summary,
                            12.,
                            FontWeight::SEMIBOLD,
                            colors.muted,
                        )),
                )
                .child(controls::action(
                    controls::button(
                        "settings-agents-recheck",
                        recheck,
                        controls::Emphasis::Normal,
                        controls::face(28., 10., 11.),
                        Some(IconName::RotateCw),
                        cx,
                    ),
                    cx.listener(|s, _, _, c| s.feedback(tr("ui.sample_detection_refreshed"), c)),
                )),
        )
        .children(super::accounts::render(settings, cx))
        .when(
            !settings.profiles.is_empty()
                || settings.profile_backup.is_some()
                || settings.auth.is_some(),
            |root| root.child(super::accounts::profiles(settings, cx)),
        )
        .child(
            div().w_full().flex().flex_col().gap(ui(8.)).children(
                settings
                    .agents
                    .iter()
                    .enumerate()
                    .map(|(index, (agent, found))| {
                        row(index, agent, found, settings.synced[index], cx)
                    }),
            ),
        )
        .child(
            div()
                .id("settings-agents-footer")
                .test_support()
                .w_full()
                .h(ui(26.))
                .flex()
                .items_center()
                .justify_between()
                .child(controls::line(
                    &t!("settings.agents_checked_at", time = DETECTED_AT),
                    11.,
                    FontWeight::NORMAL,
                    colors.faint,
                ))
                .child(controls::action(
                    controls::button(
                        "settings-agents-backups",
                        backups,
                        controls::Emphasis::Quiet,
                        controls::face(24., 5., 11.),
                        Some(IconName::ChevronRight),
                        cx,
                    ),
                    cx.listener(|_, _, _, c| c.emit(SettingsEvent::Connection(0, 2))),
                )),
        )
}

fn row(
    index: usize,
    agent: &Agent,
    found: &Detection,
    synced: bool,
    cx: &Context<Settings>,
) -> AnyElement {
    let colors = settings_colors(cx);
    let installed = matches!(found, Detection::Installed { .. });
    let mut actions = div().flex().items_center().gap(ui(6.)).flex_shrink_0();
    let mut statuses = div()
        .flex()
        .items_center()
        .gap(ui(5.))
        .min_w_0()
        .overflow_hidden();
    let mut status = local([
        "未安装",
        "Not installed",
        "未安裝",
        "未インストール",
        "미설치",
        "No instalado",
    ]);
    let mut tone = colors.missing;
    let mut note = None;
    if let Detection::Installed {
        version,
        live,
        accounts,
        note_key,
    } = found
    {
        (status, tone) = if synced {
            (tr("settings.agents_synced"), colors.ok)
        } else {
            (
                local([
                    "待处理",
                    "Pending",
                    "待處理",
                    "保留",
                    "대기 중",
                    "Pendiente",
                ]),
                colors.banner_button,
            )
        };
        statuses = statuses.child(controls::badge(colors.neutral, version, false, true, cx));
        if *live > 0 {
            let key = if *live == 1 {
                "settings.agents_live_one"
            } else {
                "settings.agents_live_other"
            };
            statuses = statuses.child(controls::badge(
                colors.info,
                &t!(key, count = live),
                false,
                false,
                cx,
            ));
        }
        if *accounts {
            actions = actions.child(account(index, cx));
        }
        actions = actions.child(controls::action(
            controls::button(
                controls::numbered("settings-agents-repair", index),
                &t!("settings.agents_repair"),
                controls::Emphasis::Normal,
                controls::face(24., 8., 11.),
                None,
                cx,
            ),
            cx.listener(move |_, _, _, c| c.emit(SettingsEvent::Connection(index, 0))),
        ));
        note = note_key.map(|key| t!(key).to_string());
    }
    div()
        .id(controls::numbered("settings-agent", index))
        .test_support()
        .aria_label(agent.name.clone())
        .w_full()
        .h(ui(if installed { 46. } else { 36. }))
        .flex_shrink_0()
        .rounded(ui(8.))
        .border_1()
        .border_color(colors.card)
        .bg(if installed { colors.fill } else { colors.body })
        .px(ui(11.))
        .flex()
        .items_center()
        .gap(ui(8.))
        .child(
            div()
                .flex_shrink_0()
                .child(agent_mark(agent, if installed { 19. } else { 16. })),
        )
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(ui(4.))
                .child(controls::line(
                    &agent.name,
                    12.,
                    FontWeight::SEMIBOLD,
                    if installed { colors.text } else { colors.label },
                ))
                .when_some(note, |label, note| {
                    label.child(
                        controls::line(&note, 9.5, FontWeight::NORMAL, colors.faint)
                            .truncate()
                            .max_w(ui(143.)),
                    )
                }),
        )
        .child(
            div()
                .id(controls::numbered("settings-agent-status", index))
                .test_support()
                .aria_label(status)
                .flex_shrink_0()
                .child(controls::badge(tone, status, installed, false, cx)),
        )
        .child(statuses)
        .child(div().flex_1())
        .when(installed, |v| v.child(actions))
        .into_any_element()
}

/// Only an installed tool advertises the account form in the status list.
/// The editor can still pick another tool when replaying the mock account flow.
fn account(index: usize, cx: &Context<Settings>) -> ObservedElement<Stateful<Div>> {
    controls::button(
        controls::numbered("settings-agents-account", index),
        &t!("settings.agents_add_account"),
        controls::Emphasis::Outline,
        controls::face(24., 8., 11.),
        Some(IconName::Plus),
        cx,
    )
    .cursor_pointer()
    .on_click(cx.listener(move |s, _, w, c| s.open_account(index, None, w, c)))
}
