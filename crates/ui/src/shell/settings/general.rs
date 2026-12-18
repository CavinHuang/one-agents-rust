//! The General, Network proxy and System & permissions tabs.
use super::SettingsEvent;
use crate::shell::widgets::ui;
use crate::shell::workbench::tr;
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FontWeight, ParentElement, Stateful, Styled,
    TestSupportExt as _, div, prelude::*,
};
use rust_i18n::t;

use super::{SECTION_GAP, Settings, controls, local};
use crate::{
    placeholder::{DATA_DIR, DETECTED_PROXY},
    shell::prefs::{EdgeStrips, Locale, Prefs, Proxy},
    theme::settings_colors,
};

/// What a chip of a language stands at, the room on either side of what it
/// says, and the room between two.
const CHIP: f32 = 34.;
const CHIP_PADDING: f32 = 13.5;
const CHIP_GAP: f32 = 8.;
/// The same for the segments of the row about the edge strips, and for the
/// proxy's, which stand a little lower in their row than the title does.
const SEGMENT: f32 = 30.;
const SEGMENT_PADDING: f32 = 10.;
const SEGMENT_GAP: f32 = 8.;
const PROXY_SEGMENT: f32 = 28.4;
const PROXY_PADDING: f32 = 11.;
const PROXY_GAP: f32 = 7.;
const PROXY_OVER: f32 = 1.1;
/// The proxy toolbar and status refresh heights.
const ROW_BUTTON: f32 = 28.;
const REFRESH: f32 = 25.;
/// What a field to type in stands at, and the box the proxy's state is in.
const FIELD: f32 = 29.5;
const STATE: f32 = 41.4;

/// The tab's sections, one under another.
pub(super) fn render(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .gap(ui(SECTION_GAP))
        .child(language(settings, cx))
        .child(workspace(settings, cx))
}

/// The languages the interface speaks, each named in itself.
fn language(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let current = settings.prefs().locale;
    let chips = div()
        .flex()
        .flex_wrap()
        .gap(ui(CHIP_GAP))
        .children(Locale::ALL.iter().map(|locale| {
            let chosen = *locale == current;
            controls::action(
                controls::segment_border(
                    controls::choice(
                        locale.key(),
                        locale.name(),
                        chosen,
                        CHIP,
                        CHIP_PADDING,
                        controls::SEGMENT,
                        cx,
                    ),
                    chosen,
                    cx,
                ),
                cx.listener(move |this, _, _, cx| this.update(|prefs| prefs.locale = *locale, cx)),
            )
        }));
    controls::section(
        controls::Form {
            head: controls::Head::Line,
            width: None,
            after: 12.4,
            bottom: controls::UNDER,
        },
        controls::titled(IconName::Globe, &t!("settings.language"), cx).into_any_element(),
        None,
        chips.into_any_element(),
        cx,
    )
}

/// What the workspace and the terminal do on their own. Its rows begin a
/// point over where the title's line ends.
fn workspace(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let prefs = settings.prefs();
    let strips =
        div()
            .flex()
            .gap(ui(SEGMENT_GAP))
            .children(
                EdgeStrips::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(index, mode)| {
                        let chosen = prefs.edge_strips == mode;
                        controls::action(
                            controls::segment_border(
                                controls::choice(
                                    controls::numbered("settings-strips", index),
                                    &mode.name(),
                                    chosen,
                                    SEGMENT,
                                    SEGMENT_PADDING,
                                    if chosen {
                                        controls::SEGMENT
                                    } else {
                                        controls::SEGMENT_REST
                                    },
                                    cx,
                                ),
                                chosen,
                                cx,
                            ),
                            cx.listener(move |this, _, _, cx| {
                                this.update(|prefs| prefs.edge_strips = mode, cx)
                            }),
                        )
                    }),
            );
    let options = div()
        .w_full()
        .flex()
        .flex_col()
        .child(toggled(
            "settings.restore",
            "settings.restore_sub",
            prefs.restore_workspace,
            "settings-restore",
            |prefs| prefs.restore_workspace = !prefs.restore_workspace,
            cx,
        ))
        .child(controls::rule(cx))
        .child(toggled(
            "settings.copy_on_select",
            "settings.copy_on_select_sub",
            prefs.copy_on_select,
            "settings-copy",
            |prefs| prefs.copy_on_select = !prefs.copy_on_select,
            cx,
        ))
        .child(controls::rule(cx))
        .child(controls::row(
            local([
                "Markdown 自动加载外链图片",
                "Load remote images in Markdown",
                "Markdown 自動載入外部圖片",
                "Markdown の外部画像を読み込む",
                "Markdown 원격 이미지 불러오기",
                "Cargar imágenes externas en Markdown",
            ]),
            tr("ui.preview_only_no_network_request"),
            controls::action(
                controls::switch_on(
                    "settings-external-images",
                    tr("ui.image"),
                    prefs.preview.external_images,
                    false,
                    cx,
                ),
                cx.listener(|s, _, _, c| {
                    s.update(
                        |p| p.preview.external_images = !p.preview.external_images,
                        c,
                    )
                }),
            )
            .into_any_element(),
            cx,
        ))
        .child(controls::rule(cx))
        .child(controls::row(
            &t!("settings.edge_strips"),
            &t!("settings.edge_strips_sub"),
            strips.into_any_element(),
            cx,
        ))
        .child(controls::rule(cx))
        .child(toggled(
            "settings.shell",
            "settings.shell_sub",
            prefs.enhanced_shell,
            "settings-shell",
            |prefs| prefs.enhanced_shell = !prefs.enhanced_shell,
            cx,
        ));
    controls::section(
        controls::Form {
            head: controls::Head::Line,
            width: None,
            after: -1.,
            bottom: 4.6,
        },
        controls::title_label(&t!("settings.workspace"), cx).into_any_element(),
        None,
        options.into_any_element(),
        cx,
    )
}

/// A row with a switch that turns the option `name` names on and off with
/// `flip`. `description` is the key of what the option does under its name.
fn toggled(
    name: &'static str,
    description: &'static str,
    on: bool,
    id: &'static str,
    flip: fn(&mut Prefs),
    cx: &mut Context<Settings>,
) -> Div {
    let name = t!(name).to_string();
    let description = t!(description).to_string();
    controls::row(
        &name,
        &description,
        controls::action(
            controls::switch_on(id, &name, on, false, cx),
            cx.listener(move |this, _, _, cx| this.update(flip, cx)),
        )
        .into_any_element(),
        cx,
    )
}

/// Where agents, installers and terminals take their proxy from, what
/// bypasses it, and whether plain shells get it too.
pub(super) fn proxy(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let prefs = settings.prefs();
    let colors = settings_colors(cx);
    let modes = div().flex().mt(ui(PROXY_OVER)).gap(ui(PROXY_GAP)).children(
        Proxy::ALL.into_iter().enumerate().map(|(index, mode)| {
            let chosen = prefs.proxy == mode;
            controls::action(
                controls::segment_border(
                    controls::choice(
                        controls::numbered("settings-proxy", index),
                        &mode.name(),
                        chosen,
                        PROXY_SEGMENT,
                        PROXY_PADDING,
                        if chosen {
                            controls::SEGMENT - 0.5
                        } else {
                            controls::SEGMENT_REST
                        },
                        cx,
                    ),
                    chosen,
                    cx,
                ),
                cx.listener(move |this, _, _, cx| this.update(|prefs| prefs.proxy = mode, cx)),
            )
        }),
    );
    // What the system has, what the user gives, or nothing.
    let state: AnyElement = match prefs.proxy {
        Proxy::System => {
            let found = div()
                .flex()
                .items_center()
                .gap(ui(8.))
                .child(controls::dot(colors.ok))
                .child(controls::line(
                    &t!("settings.proxy_system"),
                    13.,
                    FontWeight::SEMIBOLD,
                    colors.label,
                ))
                .child(controls::line(
                    DETECTED_PROXY,
                    13.,
                    FontWeight::NORMAL,
                    colors.label,
                ));
            found.into_any_element()
        }
        Proxy::Custom => field(&settings.address, "settings-proxy-address", cx).into_any_element(),
        Proxy::Off => {
            let off = t!("settings.proxy_off").to_string();
            div()
                .flex()
                .items_center()
                .gap(ui(8.))
                .child(controls::dot(colors.neutral))
                .child(controls::line(&off, 13., FontWeight::NORMAL, colors.label))
                .into_any_element()
        }
    };
    let options =
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_start()
            .child(
                div()
                    .id("settings-proxy-state")
                    .test_support()
                    .w_full()
                    .h(ui(STATE))
                    .pl(ui(10.))
                    .pr(ui(7.9))
                    .rounded(ui(8.))
                    .border_1()
                    .border_color(colors.card)
                    .bg(colors.field_fill)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(state)
                    .child(
                        controls::button(
                            "settings-proxy-refresh",
                            &t!("settings.proxy_refresh"),
                            controls::Emphasis::Normal,
                            controls::face(REFRESH, 6., 12.),
                            Some(IconName::RotateCw),
                            cx,
                        )
                        .cursor_pointer()
                        .on_click(cx.listener(move |s, _, _, c| {
                            s.feedback(tr("ui.sample_proxy_refreshed"), c)
                        })),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .mt(ui(16.3))
                    .h(ui(12.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(controls::line(
                        &t!("settings.proxy_bypass"),
                        12.,
                        FontWeight::SEMIBOLD,
                        colors.text,
                    ))
                    .child(controls::line(
                        &t!("settings.proxy_bypass_hint"),
                        10.5,
                        FontWeight::NORMAL,
                        colors.faint,
                    )),
            )
            .child(div().h(ui(7.)))
            .child(field(&settings.bypass, "settings-proxy-bypass", cx))
            .child(div().h(ui(12.8)))
            .child(controls::rule(cx))
            .child(
                controls::row(
                    &t!("settings.proxy_for_shell"),
                    &t!("settings.proxy_for_shell_sub"),
                    controls::action(
                        controls::switch_on(
                            "settings-proxy-shell",
                            &t!("settings.proxy_for_shell"),
                            prefs.proxy_for_shell,
                            false,
                            cx,
                        ),
                        cx.listener(|this, _, _, cx| {
                            this.update(|prefs| prefs.proxy_for_shell = !prefs.proxy_for_shell, cx)
                        }),
                    )
                    .into_any_element(),
                    cx,
                )
                // The row ends sooner where the way to try the proxy follows it.
                .pb(ui(11.2)),
            )
            .child(div().h(ui(2.)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(ui(8.))
                    .child(
                        controls::button(
                            "settings-proxy-test",
                            &t!("settings.proxy_test"),
                            controls::Emphasis::Normal,
                            controls::face(ROW_BUTTON, 10., 12.),
                            Some(IconName::Zap),
                            cx,
                        )
                        .cursor_pointer()
                        .on_click(cx.listener(move |s, _, _, c| {
                            let address = s.address.read(c).value().to_string();
                            let invalid = !s.prefs.proxy.valid(&address);
                            s.feedback(
                                if invalid {
                                    tr("ui.invalid_proxy_address")
                                } else {
                                    tr("ui.preview_only_no_network_request")
                                },
                                c,
                            )
                        })),
                    )
                    .child(super::plugins::ip_button("settings-proxy-ip", cx)),
            )
            .child(div().mt(ui(15.2)).child(controls::line(
                &t!("ui.preview_only_no_network_request"),
                11.5,
                FontWeight::NORMAL,
                colors.faint,
            )));
    controls::section(
        controls::Form {
            head: controls::Head::Toolbar,
            width: None,
            after: 15.3,
            bottom: 17.,
        },
        controls::titled(IconName::Network, &t!("settings.proxy"), cx).into_any_element(),
        Some(modes.into_any_element()),
        options.into_any_element(),
        cx,
    )
}

/// A field to type in, with the text of `input` in it.
fn field(
    input: &Entity<InputState>,
    key: &'static str,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let colors = settings_colors(cx);
    div()
        .id(key)
        .test_support()
        .w_full()
        .h(ui(FIELD))
        .pl(ui(13.))
        .pr(ui(8.))
        .rounded(ui(8.))
        .border_1()
        .border_color(colors.field_border)
        .bg(colors.field_fill)
        .flex()
        .items_center()
        .child(
            Input::new(input)
                .appearance(false)
                .p_0()
                .text_size(ui(11.5))
                .line_height(ui(FIELD)),
        )
}

/// Always-visible permission rows and a separate maintenance group. All
/// actions stay inside the app; paths and the operating-system states are samples.
pub(super) fn permissions(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let colors = settings_colors(cx);
    let [notify, files] = settings.permissions;
    let waiting = notify != 1 || files > 1;
    let summary = if waiting {
        local([
            "待处理",
            "Needs attention",
            "待處理",
            "要確認",
            "확인 필요",
            "Requiere atención",
        ])
    } else {
        local(["已就绪", "Ready", "已就緒", "準備完了", "준비됨", "Listo"])
    };
    let check = local([
        "重新检查",
        "Check again",
        "重新檢查",
        "再確認",
        "다시 확인",
        "Comprobar de nuevo",
    ]);
    let preferences = local([
        "前往设置 ↗",
        "Open settings ↗",
        "前往設定 ↗",
        "設定を開く ↗",
        "설정 열기 ↗",
        "Abrir ajustes ↗",
    ]);
    let on_task = local([
        "任务完成或需要确认时接收通知",
        "Get a notification when a task finishes or needs confirmation",
        "任務完成或需要確認時接收通知",
        "タスクの完了時や確認が必要なときに通知を受け取る",
        "작업이 완료되거나 확인이 필요할 때 알림 받기",
        "Recibe un aviso al finalizar una tarea o cuando necesite confirmación",
    ]);
    let on_file = local([
        "打开项目或文件时按需请求访问",
        "Request access as needed when opening projects or files",
        "開啟專案或檔案時按需請求存取",
        "プロジェクトやファイルを開くときに必要に応じてアクセスを要求",
        "프로젝트나 파일을 열 때 필요한 액세스 요청",
        "Solicita acceso cuando abras un proyecto o un archivo",
    ]);
    let maintenance = local([
        "诊断与维护",
        "Diagnostics and maintenance",
        "診斷與維護",
        "診断とメンテナンス",
        "진단 및 유지 관리",
        "Diagnóstico y mantenimiento",
    ]);
    let diagnostics = local([
        "诊断日志",
        "Diagnostic logs",
        "診斷記錄",
        "診断ログ",
        "진단 로그",
        "Registros de diagnóstico",
    ]);
    let healthy = local([
        "无异常",
        "No issues",
        "無異常",
        "異常なし",
        "이상 없음",
        "Sin incidencias",
    ]);
    let view_logs = local([
        "查看日志",
        "View logs",
        "查看記錄",
        "ログを表示",
        "로그 보기",
        "Ver registros",
    ]);
    let data = local([
        "数据目录",
        "Data directory",
        "資料目錄",
        "データフォルダー",
        "데이터 폴더",
        "Carpeta de datos",
    ]);
    let folder = local([
        "打开目录",
        "Open folder",
        "開啟目錄",
        "フォルダーを開く",
        "폴더 열기",
        "Abrir carpeta",
    ]);
    let guide = local([
        "新手引导",
        "Getting started",
        "新手引導",
        "はじめに",
        "시작하기",
        "Primeros pasos",
    ]);
    let guide_help = local([
        "重新配置外观、Agent 和工作区",
        "Set up appearance, agents, and workspace again",
        "重新設定外觀、Agent 和工作區",
        "外観、エージェント、ワークスペースを再設定",
        "모양, 에이전트 및 작업 공간 다시 설정",
        "Vuelve a configurar la apariencia, los agentes y el espacio de trabajo",
    ]);
    let reopen = local([
        "重新打开 →",
        "Reopen →",
        "重新開啟 →",
        "もう一度開く →",
        "다시 열기 →",
        "Reabrir →",
    ]);

    let button = |id, text| {
        controls::button(
            id,
            text,
            controls::Emphasis::Normal,
            controls::face(27., 9., 11.),
            None,
            cx,
        )
    };
    let row = |icon, title, badge, detail, actions| {
        let mut heading = div()
            .flex()
            .items_center()
            .gap(ui(7.))
            .child(controls::line(
                title,
                12.5,
                FontWeight::SEMIBOLD,
                colors.text,
            ));
        if let Some((tone, text)) = badge {
            heading = heading.child(controls::badge(tone, text, false, false, cx));
        }
        div()
            .w_full()
            .min_h(ui(60.))
            .px(ui(12.))
            .py(ui(8.))
            .flex()
            .items_center()
            .gap(ui(10.))
            .child(
                div()
                    .size(ui(34.))
                    .flex_shrink_0()
                    .rounded(ui(8.))
                    .bg(colors.outline_fill)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::shell::widgets::icon(icon, 15., colors.accent_text)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(ui(5.))
                    .child(heading)
                    .child(controls::line(
                        detail,
                        11.,
                        FontWeight::NORMAL,
                        colors.muted,
                    )),
            )
            .child(actions)
    };
    let card = |id| {
        div()
            .id(id)
            .test_support()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .rounded(ui(10.))
            .border_1()
            .border_color(colors.card)
            .bg(colors.fill)
    };
    let open_permission = |is_file, label, state, hint| {
        let action = button(
            if is_file {
                "permission-disk"
            } else {
                "permission-notify"
            },
            preferences,
        );
        row(
            if is_file {
                IconName::FolderOpen
            } else {
                IconName::Bell
            },
            label,
            Some((
                if state < 2 { colors.ok } else { colors.neutral },
                permission_text(is_file, state),
            )),
            hint,
            controls::action(
                action,
                cx.listener(move |s, _, _, c| {
                    let state = &mut s.permissions[usize::from(is_file)];
                    if *state == 3 {
                        s.feedback(tr("extra.openfail"), c);
                    } else {
                        *state = 1;
                        s.feedback(tr("ui.preview_only_no_system_changes"), c);
                    }
                }),
            )
            .into_any_element(),
        )
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(ui(8.))
                .child(controls::title_label(&t!("settings.permissions"), cx))
                .child(controls::badge(
                    if waiting { colors.neutral } else { colors.ok },
                    summary,
                    true,
                    false,
                    cx,
                ))
                .child(div().flex_1())
                .child(controls::action(
                    button("settings-permissions-check", check),
                    cx.listener(|s, _, _, c| {
                        s.feedback(
                            format!(
                                "{} · {} · {}",
                                permission_text(false, s.permissions[0]),
                                permission_text(true, s.permissions[1]),
                                tr("ui.preview_only_no_system_changes")
                            ),
                            c,
                        )
                    }),
                )),
        )
        .child(
            card("permission-rows")
                .mt(ui(7.))
                .child(open_permission(
                    false,
                    tr("ui.notifications"),
                    notify,
                    on_task,
                ))
                .child(controls::rule(cx))
                .child(open_permission(true, tr("ui.file_access"), files, on_file)),
        )
        .child(
            div()
                .mt(ui(21.))
                .mb(ui(8.))
                .child(controls::title_label(maintenance, cx)),
        )
        .child(
            card("settings-maintenance")
                .child(row(
                    IconName::FileText,
                    diagnostics,
                    Some((colors.ok, healthy)),
                    view_logs,
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap(ui(5.))
                        .child(controls::action(
                            button("settings-diagnostics", view_logs),
                            cx.listener(|_, _, _, c| c.emit(SettingsEvent::Diagnostics)),
                        ))
                        .child(controls::action(
                            button("settings-diagnostics-dir", folder),
                            cx.listener(|s, _, _, c| {
                                s.feedback(format!("{DATA_DIR} · {}", tr("ui.preview")), c)
                            }),
                        ))
                        .into_any_element(),
                ))
                .child(controls::rule(cx))
                .child(row(
                    IconName::FolderOpen,
                    data,
                    None,
                    DATA_DIR,
                    controls::action(
                        button("settings-data-dir", folder),
                        cx.listener(|s, _, _, c| {
                            s.feedback(format!("{DATA_DIR} · {}", tr("ui.preview")), c)
                        }),
                    )
                    .into_any_element(),
                ))
                .child(controls::rule(cx))
                .child(row(
                    IconName::Sparkles,
                    guide,
                    None,
                    guide_help,
                    controls::action(
                        button("settings-onboarding", reopen),
                        cx.listener(|_, _, _, c| c.emit(SettingsEvent::Guide)),
                    )
                    .into_any_element(),
                )),
        )
}

fn permission_text(is_file: bool, state: u8) -> &'static str {
    match (is_file, state) {
        (_, 2) => tr("extra.denied"),
        (_, 3) => tr("extra.openfail"),
        (true, _) => local([
            "按需授权",
            "On demand",
            "按需授權",
            "必要に応じて許可",
            "필요 시 허용",
            "Bajo demanda",
        ]),
        (false, 1) => local([
            "已允许",
            "Allowed",
            "已允許",
            "許可済み",
            "허용됨",
            "Permitido",
        ]),
        _ => tr("ui.not_requested"),
    }
}
