//! The command palette: a field to type in over a list of everything the
//! shell can do, in groups. What is typed narrows the list, the arrow keys
//! move the highlight and Enter runs what it is on. It closes on Escape, on a
//! click outside and once a command ran.
use crate::shell::widgets::ui;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, Entity, EventEmitter, Focusable as _, FontWeight,
    Hsla, InteractiveElement, MouseButton, ParentElement, Render, ScrollEvent, Styled,
    Subscription, TestSupportExt as _, Window, canvas, div, prelude::*, px,
};
use rust_i18n::t;

use super::widgets::{icon, label, modal_veil, mono, paint_frame};
use super::{AppShell, Preset, SidebarMode, shortcuts};
use super::{
    prefs::{Locale, THEMES},
    workbench::tr,
};
use crate::{placeholder::SHELL, theme::shell_colors};

/// The palette's width, and how far below the top of the window it opens.
pub const WIDTH: f32 = 596.;
pub const TOP: f32 = 82.5;
/// The key that opens the palette, as its footer shows it.
pub const PALETTE_KEY: &str = shortcuts::key("⌘K", "Ctrl+K");

/// The most the list is tall before it scrolls.
const LIST_MAX_HEIGHT: f32 = 369.;
/// The frame's thickness and the radius of its corners.
const BORDER: f32 = 1.;
const RADIUS: f32 = 12.;
/// The field above the list and the hints under it.
const SEARCH_HEIGHT: f32 = 46.;
const FOOTER_HEIGHT: f32 = 28.;
/// What the list says when nothing matched, and how tall that is; and the
/// count of commands in the field, and the key in the hints under the list.
const EMPTY_HEIGHT: f32 = 96.;
const COUNT_HEIGHT: f32 = 21.;
/// A key cap: 21 tall, 19.5 wide for the key in the hints and as wide as
/// its key needs at the end of a row.
const CAP_HEIGHT: f32 = 21.;
const HINT_KEY_WIDTH: f32 = 19.5;
/// The rows of the list: a group's name, a command, the room above the first
/// group and the gap between two.
const HEADING_HEIGHT: f32 = 22.;
const ROW_HEIGHT: f32 = 39.25;
const LIST_PADDING_TOP: f32 = 7.;
const SECTION_GAP: f32 = 8.;
/// The highlighted row is a bar inside its row: this far under the row's
/// top, this tall, this far in from the list's edges and with corners of
/// this radius.
const BAR_TOP: f32 = 1.5;
const BAR_HEIGHT: f32 = 36.5;
const BAR_SIDE: f32 = 8.;
const BAR_RADIUS: f32 = 8.;
/// What a row keeps between its parts: the room before the group's name, the
/// mark's box, and the space after it, after the name and before the key cap.
const HEADING_INSET: f32 = 17.9;
const MARK: f32 = 16.;
const ROW_LEAD: f32 = BAR_SIDE + 12.;
const AFTER_MARK: f32 = 11.4;
const AFTER_TITLE: f32 = 8.;
const ROW_TRAIL: f32 = BAR_SIDE + 10.5;
/// The field: where its key begins, the room after the key and before the
/// count, and how far the count is from the frame.
const SEARCH_LEAD: f32 = 16.;
const SEARCH_KEY: f32 = 17.;
const AFTER_KEY: f32 = 15.3;
const BEFORE_COUNT: f32 = 8.;
const SEARCH_TRAIL: f32 = 15.;

/// A group of commands, listed under its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Start,
    Workspace,
    Backdrop,
    Language,
    Themes,
    Agents,
    Application,
}

impl Group {
    fn title(self) -> String {
        match self {
            Self::Start => t!("palette.section.start"),
            Self::Workspace => t!("palette.section.workspace"),
            Self::Backdrop => t!("palette.section.backdrop"),
            Self::Language => tr("ui.language").into(),
            Self::Themes => tr("ui.themes").into(),
            Self::Agents => tr("ui.agents_connections").into(),
            Self::Application => tr("ui.application").into(),
        }
        .to_string()
    }
}

/// What a command does. The shell runs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandId {
    /// Start a session with the agent at this place among the snapshot's.
    Agent(usize),
    Dashboard,
    Overview,
    ProjectMatrix,
    Settings,
    ToggleSidebar,
    ToggleRail,
    NextWaiting,
    Scene(Preset),
    Project,
    Files,
    FileWindow,
    Rename,
    Next,
    WeChat,
    Ip,
    Recent,
    History,
    PromptSearch,
    MarkUnread,
    SettingsTab(super::settings::Tab),
    Previous,
    Find,
    Handoff,
    Fork,
    Review,
    Restore,
    Zoom(i8),
    Language(Locale),
    Theme(usize),
    ThemeMode(super::prefs::ThemeModeChoice),
    Agents,
    Guide,
    Diagnostics,
    About,
    NewWindow,
    #[cfg(windows)]
    OpenOnDisplay,
    #[cfg(windows)]
    MoveToDisplay,
    Shortcuts,
    CheckUpdate,
    DataDir,
    Config(usize),
    Repair(usize),
    Scale(super::prefs::Scale),
    Install(usize),
    AddAccount,
    Rescan,
    /// Freeze the scene, or let it move again.
    Still(bool),
}

/// One thing the palette can run.
#[derive(Debug, Clone)]
pub struct Command {
    pub id: CommandId,
    group: Group,
    /// What the command is called.
    pub title: String,
    /// What it does, in a few words after its name.
    pub description: String,
    /// The key that runs it without the palette, as a key cap writes it.
    pub shortcut: Option<&'static str>,
    /// The icon in front of it, unless it starts an agent.
    icon: Option<IconName>,
    /// The agent it starts, when it starts one.
    mark: Option<crate::placeholder::Agent>,
}

/// Everything the palette lists for the shell as it is now, group by group:
/// the agents to start, then what the workspace does, then the scenes.
pub fn commands(shell: &AppShell) -> Vec<Command> {
    let mut commands: Vec<Command> = shell
        .data()
        .agents
        .iter()
        .enumerate()
        .map(|(index, agent)| Command {
            id: CommandId::Agent(index),
            group: Group::Start,
            title: t!("palette.start", agent = agent.name.as_str()).to_string(),
            description: t!("palette.start_sub").to_string(),
            // The plain shell has a key of its own.
            shortcut: (index == SHELL).then_some(shortcuts::SHELL_KEY),
            icon: None,
            mark: Some(agent.clone()),
        })
        .collect();
    let mut add = |id, title: String, description: String, shortcut, icon| {
        commands.push(Command {
            id,
            group: Group::Workspace,
            title,
            description,
            shortcut,
            icon: Some(icon),
            mark: None,
        })
    };
    add(
        CommandId::Handoff,
        tr("ui.hand_off_to_a_new_session").into(),
        tr("ui.carry_over_progress_and_the_next").into(),
        None,
        IconName::Split,
    );
    add(
        CommandId::Project,
        tr("ui.new_or_open_project").into(),
        tr("ui.choose_a_folder_and_an_agent").into(),
        None,
        IconName::Folder,
    );
    add(
        CommandId::Dashboard,
        t!("palette.dashboard").to_string(),
        t!("palette.dashboard_sub").to_string(),
        Some(shortcuts::DASHBOARD_KEY),
        IconName::LayoutDashboard,
    );
    add(
        CommandId::Overview,
        t!("palette.overview").to_string(),
        t!("palette.overview_sub").to_string(),
        None,
        IconName::Layers,
    );
    add(
        CommandId::ProjectMatrix,
        tr("matrix.command").into(),
        tr("matrix.description").into(),
        Some(shortcuts::OVERVIEW_KEY),
        IconName::Grid2x2,
    );
    add(
        CommandId::ToggleSidebar,
        if shell.sidebar().mode == SidebarMode::Hidden {
            t!("palette.show_sidebar")
        } else {
            t!("palette.hide_sidebar")
        }
        .to_string(),
        t!("palette.sidebar_sub").to_string(),
        Some(shortcuts::SIDEBAR_KEY),
        IconName::PanelLeft,
    );
    add(
        CommandId::ToggleRail,
        if shell.sidebar().mode == SidebarMode::Rail {
            t!("palette.expand_sidebar")
        } else {
            t!("palette.collapse_sidebar")
        }
        .to_string(),
        t!("palette.rail_sub").to_string(),
        None,
        IconName::PanelLeftClose,
    );
    add(
        CommandId::NextWaiting,
        t!("palette.next_waiting").to_string(),
        t!("palette.next_waiting_sub").to_string(),
        Some(shortcuts::NEXT_WAITING_KEY),
        IconName::Bell,
    );
    add(
        CommandId::Settings,
        t!("palette.settings").to_string(),
        t!("palette.settings_sub").to_string(),
        Some(shortcuts::SETTINGS_KEY),
        IconName::Settings,
    );
    for (id, title, key) in [
        (
            CommandId::Files,
            tr("ui.project_files_and_changes"),
            Some(shortcuts::FILES_KEY),
        ),
        (CommandId::Recent, tr("ui.recent_projects"), None),
        (
            CommandId::History,
            tr("menu.history"),
            Some(shortcuts::HISTORY_KEY),
        ),
        (
            CommandId::Previous,
            tr("ui.previous_session"),
            Some(shortcuts::PREVIOUS_KEY),
        ),
        (
            CommandId::Find,
            tr("ui.find_in_terminal"),
            Some(shortcuts::FIND_KEY),
        ),
        (CommandId::Fork, tr("ui.fork_session"), None),
        (CommandId::Review, tr("menu.independent_review"), None),
        (
            CommandId::Restore,
            tr("ui.restore_closed_session"),
            Some(shortcuts::RESTORE_KEY),
        ),
        (
            CommandId::Zoom(1),
            tr("menu.zoom_in"),
            Some(shortcuts::ZOOM_IN_KEY),
        ),
        (
            CommandId::Zoom(-1),
            tr("menu.zoom_out"),
            Some(shortcuts::ZOOM_OUT_KEY),
        ),
        (
            CommandId::Zoom(0),
            tr("ui.reset_zoom"),
            Some(shortcuts::ZOOM_RESET_KEY),
        ),
        (
            CommandId::NewWindow,
            tr("ui.new_window"),
            Some(shortcuts::WINDOW_KEY),
        ),
    ] {
        let (description, icon) = match id {
            CommandId::NewWindow => (tr("ui.open_a_separate_workspace"), IconName::Layers),
            CommandId::History => (
                tr("ui.view_or_reuse_past_requests"),
                IconName::RotateCcwClock,
            ),
            CommandId::Files => (tr("ui.browse_files_and_local_edits"), IconName::Folder),
            CommandId::Zoom(0) => (tr("ui.use_the_default_font_size"), IconName::RotateCw),
            CommandId::Zoom(_) => (tr("ui.current_terminal_only"), IconName::Sparkles),
            CommandId::Fork => (tr("ui.continue_in_parallel"), IconName::Split),
            CommandId::Review => (
                tr("ui.ask_another_agent_to_review_changes"),
                IconName::BadgeCheck,
            ),
            CommandId::Recent | CommandId::Restore | CommandId::Previous => {
                ("", IconName::RotateCcwClock)
            }
            _ => ("", IconName::Search),
        };
        add(id, title.into(), description.into(), key, icon);
    }
    add(
        CommandId::PromptSearch,
        tr("prompt_search.title").into(),
        tr("prompt_search.placeholder").into(),
        cfg!(windows).then_some(shortcuts::PROMPT_SEARCH_KEY),
        IconName::Search,
    );
    #[cfg(windows)]
    for (id, placement) in [
        (CommandId::OpenOnDisplay, super::screens::Placement::Open),
        (CommandId::MoveToDisplay, super::screens::Placement::Move),
    ] {
        add(
            id,
            placement.title().into(),
            placement.description().into(),
            None,
            IconName::Monitor,
        );
    }
    if cfg!(windows) {
        add(
            CommandId::MarkUnread,
            tr("prompt_search.mark_unread").into(),
            tr("prompt_search.unread_hint").into(),
            Some(shortcuts::UNREAD_KEY),
            IconName::Bell,
        );
    }
    for tab in [
        super::settings::Tab::Proxy,
        super::settings::Tab::System,
        super::settings::Tab::Plugins,
    ] {
        add(
            CommandId::SettingsTab(tab),
            tab.name(),
            String::new(),
            None,
            IconName::SlidersHorizontal,
        );
    }
    for (id, title, hint, key, icon) in [
        (
            CommandId::FileWindow,
            "palette.file_window",
            "palette.file_window_sub",
            None,
            IconName::ExternalLink,
        ),
        (
            CommandId::Rename,
            "ui.rename_session",
            "terminal.rename_hint",
            Some(shortcuts::RENAME_KEY),
            IconName::Pencil,
        ),
        (
            CommandId::Next,
            "ui.next_session",
            "palette.next_session_sub",
            Some(shortcuts::NEXT_KEY),
            IconName::ChevronRight,
        ),
        (
            CommandId::WeChat,
            "companion.wechat",
            "palette.wechat_sub",
            None,
            IconName::Link,
        ),
        (
            CommandId::Ip,
            "companion.ip",
            "palette.ip_sub",
            None,
            IconName::Search,
        ),
    ] {
        add(id, tr(title).into(), tr(hint).into(), key, icon);
    }
    for (preset, icon) in [
        (Preset::Rainy, IconName::CloudRain),
        (Preset::Fireflies, IconName::Sparkles),
        (Preset::Starfall, IconName::Star),
        (Preset::Bokeh, IconName::Aperture),
        (Preset::Off, IconName::Square),
    ] {
        let scene = preset.title();
        commands.push(Command {
            id: CommandId::Scene(preset),
            group: Group::Backdrop,
            title: t!("palette.scene", scene = scene.as_str()).to_string(),
            description: t!("palette.scene_sub").to_string(),
            shortcut: None,
            icon: Some(icon),
            mark: None,
        });
    }
    // A plain surface has no frame to keep.
    if shell.backdrop().preset() != Preset::Off {
        let frozen = shell.backdrop().eco();
        commands.push(Command {
            id: CommandId::Still(!frozen),
            group: Group::Backdrop,
            title: if frozen {
                t!("palette.unfreeze")
            } else {
                t!("palette.freeze")
            }
            .to_string(),
            description: t!("palette.freeze_sub").to_string(),
            shortcut: None,
            icon: Some(if frozen {
                IconName::Play
            } else {
                IconName::Pause
            }),
            mark: None,
        });
    }
    let mut extra = |group, id, title: &str, icon| {
        commands.push(Command {
            id,
            group,
            title: title.into(),
            description: String::new(),
            shortcut: None,
            icon: Some(icon),
            mark: None,
        });
    };
    for l in Locale::ALL {
        extra(
            Group::Language,
            CommandId::Language(l),
            l.name(),
            IconName::Settings,
        )
    }
    use super::prefs::ThemeModeChoice::{Dark, Light, System};
    for (mode, key) in [
        (System, "palette.theme_system"),
        (Light, "palette.theme_light"),
        (Dark, "palette.theme_dark"),
    ] {
        extra(
            Group::Themes,
            CommandId::ThemeMode(mode),
            tr(key),
            IconName::Palette,
        );
    }
    for (i, (name, _, _)) in THEMES.iter().enumerate() {
        extra(Group::Themes, CommandId::Theme(i), name, IconName::Palette)
    }
    extra(
        Group::Agents,
        CommandId::Agents,
        tr("ui.manage_agents_and_accounts"),
        IconName::Bot,
    );
    extra(
        Group::Agents,
        CommandId::Rescan,
        tr("ui.rescan_connections"),
        IconName::RefreshCw,
    );
    extra(
        Group::Agents,
        CommandId::AddAccount,
        tr("ui.add_account_action"),
        IconName::Plus,
    );
    for (index, agent) in shell.data().agents.iter().enumerate().take(SHELL) {
        let (id, label) = if shell.ui.installed[index] {
            (CommandId::Repair(index), tr("ui.check_setup"))
        } else {
            (CommandId::Install(index), tr("ui.installation_guide"))
        };
        extra(
            Group::Agents,
            id,
            &format!("{label} · {}", agent.name),
            IconName::Bot,
        );
        if shell.ui.installed[index] {
            extra(
                Group::Agents,
                CommandId::Config(index),
                &format!("{} · {}", tr("ui.configuration"), agent.name),
                IconName::Folder,
            );
        }
    }
    extra(
        Group::Application,
        CommandId::DataDir,
        tr("ui.data_directory"),
        IconName::Folder,
    );
    extra(
        Group::Application,
        CommandId::CheckUpdate,
        tr("ui.check_for_updates"),
        IconName::RefreshCw,
    );
    extra(
        Group::Application,
        CommandId::Shortcuts,
        tr("menu.keyboard"),
        IconName::Command,
    );
    extra(
        Group::Application,
        CommandId::Guide,
        tr("menu.setup_guide"),
        IconName::Sparkles,
    );
    extra(
        Group::Application,
        CommandId::Diagnostics,
        tr("ui.diagnostics"),
        IconName::Settings,
    );
    extra(
        Group::Application,
        CommandId::About,
        tr("ui.about_onerust"),
        IconName::Settings,
    );
    for cmd in &mut commands {
        if let CommandId::Theme(i) = cmd.id {
            cmd.description = if shell.prefs.theme == i {
                tr("ui.in_use")
            } else {
                tr("ui.preview_with_and_apply_with_return")
            }
            .into();
        }
    }
    commands
}

/// Whether a command is found by a query: every word of the query occurs in
/// its name or in what it does, capital letters aside.
fn matches(command: &Command, query: &str) -> bool {
    let text = format!("{} {}", command.title, command.description).to_lowercase();
    query
        .split_whitespace()
        .all(|word| text.contains(&word.to_lowercase()))
}

/// A line of the list: a group's name, or a command that matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Heading(Group),
    /// The command's place among them all.
    Item(usize),
}

impl Row {
    fn height(self) -> f32 {
        match self {
            Self::Heading(_) => HEADING_HEIGHT,
            Self::Item(_) => ROW_HEIGHT,
        }
    }
}

/// A row and its distance from the top of the list.
#[derive(Debug, Clone, Copy)]
struct Line {
    row: Row,
    top: f32,
}

/// Lay the commands that matched out under their group's name, in the order
/// they come: the commands of a group follow one another.
fn layout(commands: &[Command], matched: &[usize]) -> Vec<Line> {
    let mut lines = Vec::with_capacity(matched.len() * 2);
    let (mut top, mut group) = (LIST_PADDING_TOP, None);
    for &index in matched {
        let command = &commands[index];
        if group != Some(command.group) {
            // A group's name comes after a gap, except in the first group.
            top += SECTION_GAP * f32::from(group.is_some());
            lines.push(Line {
                row: Row::Heading(command.group),
                top,
            });
            top += HEADING_HEIGHT;
            group = Some(command.group);
        }
        lines.push(Line {
            row: Row::Item(index),
            top,
        });
        top += ROW_HEIGHT;
    }
    lines
}

/// How tall the list is from its top to the end of its last row.
fn content_height(lines: &[Line]) -> f32 {
    lines.last().map_or(0., |line| line.top + line.row.height())
}

/// How far down the list is scrolled for a row to be whole inside a window
/// `viewport` tall: the least change of `offset` that brings it in. The list
/// never scrolls above its top.
fn reveal(offset: f32, viewport: f32, top: f32, height: f32) -> f32 {
    if top < offset {
        top.max(0.)
    } else if top + height > offset + viewport {
        (top + height - viewport).max(0.)
    } else {
        offset
    }
}

/// What the palette asks the shell for.
pub enum PaletteEvent {
    Preview(Option<usize>),
    /// Run a command. The palette closes before it runs.
    Run(CommandId),
    Close,
}

/// The palette while it is open. The shell creates it with the commands to
/// list and drops it when it closes.
pub struct Palette {
    input: Entity<InputState>,
    commands: Vec<Command>,
    /// The query the rows were filtered by.
    query: String,
    lines: Vec<Line>,
    /// The commands that matched the query, by their place among them all.
    matched: Vec<usize>,
    /// Which of them is highlighted.
    selected: usize,
    /// How far down the list is scrolled.
    offset: f32,
    /// How tall the list's window was on the last frame.
    viewport: f32,
    /// Looks at every keystroke before anything else does.
    _interceptor: Subscription,
    _subscription: Subscription,
}

impl EventEmitter<PaletteEvent> for Palette {}

impl Palette {
    /// A palette listing `commands`, with its field focused and empty.
    pub fn new(commands: Vec<Command>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        input.update(cx, |input, cx| input.focus(window, cx));
        let subscription = cx.subscribe_in(&input, window, |_, _, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        // The arrows, Enter and Escape belong to the list, but the field has
        // the focus, and a key bound on the focused element is handled before
        // anything above it hears of it. So the palette reads every keystroke
        // first and keeps the four that are its own.
        let palette = cx.entity().downgrade();
        let focused = input.read(cx).focus_handle(cx);
        let interceptor = cx.intercept_keystrokes(move |event, window, cx| {
            let key = event.keystroke.key.as_str();
            if !focused.is_focused(window) || event.keystroke.modifiers.modified() {
                return;
            }
            if matches!(key, "up" | "down" | "enter" | "escape") {
                let Some(palette) = palette.upgrade() else {
                    return;
                };
                palette.update(cx, |palette, cx| palette.key(key, cx));
            }
        });
        let mut palette = Self {
            input,
            commands,
            query: String::new(),
            lines: Vec::new(),
            matched: Vec::new(),
            selected: 0,
            offset: 0.,
            viewport: 0.,
            _interceptor: interceptor,
            _subscription: subscription,
        };
        // With nothing typed every command is listed.
        palette.filter("");
        palette
    }

    /// The highlighted command, when one is.
    pub fn selected(&self) -> Option<CommandId> {
        self.matched
            .get(self.selected)
            .map(|&index| self.commands[index].id)
    }

    /// How many commands the query leaves.
    pub fn matched(&self) -> usize {
        self.matched.len()
    }

    /// Narrow the list to the commands `query` finds, and start again at the top.
    fn filter(&mut self, query: &str) {
        self.query = query.to_string();
        self.matched = (0..self.commands.len())
            .filter(|&index| matches(&self.commands[index], query))
            .collect();
        self.lines = if query.trim().is_empty() {
            layout(&self.commands, &self.matched)
        } else {
            self.matched
                .iter()
                .enumerate()
                .map(|(i, index)| Line {
                    row: Row::Item(*index),
                    top: LIST_PADDING_TOP + i as f32 * ROW_HEIGHT,
                })
                .collect()
        };
        self.selected = 0;
        self.offset = 0.;
    }

    /// Where the list cannot be scrolled past its last row.
    fn clamp_offset(&self, offset: f32) -> f32 {
        offset.clamp(0., (content_height(&self.lines) - self.viewport).max(0.))
    }

    fn preview(&self, cx: &mut Context<Self>) {
        cx.emit(PaletteEvent::Preview(match self.selected() {
            Some(CommandId::Theme(i)) => Some(i),
            _ => None,
        }))
    }
    /// Move the highlight by `step` commands, around the ends of the list,
    /// and scroll after it.
    fn select_by(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.matched.len() as isize;
        if count == 0 {
            return;
        }
        self.selected = (self.selected as isize + step).rem_euclid(count) as usize;
        let highlighted = self.matched[self.selected];
        let line = self
            .lines
            .iter()
            .find(|line| matches!(line.row, Row::Item(index) if index == highlighted));
        if let Some(line) = line {
            self.offset = reveal(self.offset, self.viewport, line.top, ROW_HEIGHT);
        }
        self.preview(cx);
        cx.notify();
    }

    /// Highlight the command at `selected`, which the pointer rests on. The
    /// list does not scroll: a row half shown at the edge of the list would
    /// otherwise slide under the pointer and take the highlight again.
    fn hover(&mut self, selected: usize, cx: &mut Context<Self>) {
        if self.selected != selected && selected < self.matched.len() {
            self.selected = selected;
            self.preview(cx);
            cx.notify();
        }
    }

    /// Run the command at `selected`, which was clicked.
    fn click(&mut self, selected: usize, cx: &mut Context<Self>) {
        if selected < self.matched.len() {
            self.selected = selected;
            self.confirm(cx);
        }
    }

    /// Run the highlighted command.
    fn confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected() {
            cx.emit(PaletteEvent::Run(id));
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(PaletteEvent::Close);
    }

    /// The keys the palette keeps to itself.
    fn key(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "up" => self.select_by(-1, cx),
            "down" => self.select_by(1, cx),
            "enter" => self.confirm(cx),
            "escape" => self.close(cx),
            _ => {}
        }
    }

    /// Scroll the list down by `delta` points.
    fn scroll_by(&mut self, delta: f32, cx: &mut Context<Self>) {
        let offset = self.clamp_offset(self.offset + delta);
        if offset != self.offset {
            self.offset = offset;
            cx.notify();
        }
    }
}

impl Render for Palette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.input.read(cx).value().to_string();
        if query != self.query {
            self.filter(&query);
            self.preview(cx);
        }
        let colors = shell_colors(cx);
        let veil = modal_veil(cx);
        // The list takes what its rows need, up to its own limit and to what
        // the window leaves between the field and the hints.
        let room = (window.bounds().size.height.as_f32()
            - TOP
            - BORDER * 2.
            - SEARCH_HEIGHT
            - 2.
            - FOOTER_HEIGHT)
            .max(0.);
        let wanted = if self.lines.is_empty() {
            EMPTY_HEIGHT
        } else {
            content_height(&self.lines)
        };
        self.viewport = wanted.min(LIST_MAX_HEIGHT).min(room);
        self.offset = self.clamp_offset(self.offset);

        let frame = [
            colors.palette_fill,
            colors.palette_border,
            colors.palette_sheen,
        ];
        let placeholder = t!("palette.placeholder").to_string();
        let empty = t!("palette.empty").to_string();
        let hints = [
            t!("palette.footer_move").to_string(),
            t!("palette.footer_run").to_string(),
            t!("palette.footer_close").to_string(),
        ];
        let count = self.matched.len().to_string();
        let width = window.bounds().size.width.as_f32();

        div()
            .id("palette-layer")
            .test_support()
            .absolute()
            .inset_0()
            .bg(veil)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.close(cx)),
            )
            .child(
                div()
                    .id("palette")
                    .test_support()
                    .absolute()
                    .left(px((width - WIDTH) / 2.))
                    .top(px(TOP))
                    .w(px(WIDTH))
                    // A press inside the panel is not a press outside it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        canvas(
                            |bounds, _, _| bounds,
                            move |bounds, _, window, _| paint_frame(bounds, frame, RADIUS, window),
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .relative()
                            .py(px(BORDER))
                            .flex()
                            .flex_col()
                            .child(search(&self.input, &query, &placeholder, &count, cx))
                            .child(rule(colors.palette_border))
                            .child(self.list(&empty, cx))
                            .child(rule(colors.palette_border))
                            .child(footer(&hints, cx)),
                    ),
            )
    }
}

impl Palette {
    /// The list under the field: its rows, each where the layout puts it,
    /// scrolled by as much as they are.
    fn list(&self, empty: &str, cx: &Context<Self>) -> AnyElement {
        let colors = shell_colors(cx);
        div()
            .id("palette-list")
            .test_support()
            .relative()
            .mx(px(BORDER))
            .h(px(self.viewport))
            .overflow_hidden()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                let delta = event.delta.pixel_delta(window.line_height()).y.as_f32();
                this.scroll_by(delta, cx);
            }))
            .child(
                div()
                    .relative()
                    .top(px(-self.offset))
                    .when(self.lines.is_empty(), |list| {
                        list.child(
                            div()
                                .id("palette-empty")
                                .test_support()
                                .aria_label(empty.to_string())
                                .h(px(EMPTY_HEIGHT))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(label(empty, 13., FontWeight::NORMAL, colors.palette_muted)),
                        )
                    })
                    .children(self.lines.iter().map(|line| self.line(line, cx))),
            )
            .into_any_element()
    }

    /// One line of the list, a group's name or a command, at the height the
    /// layout gave it.
    fn line(&self, line: &Line, cx: &Context<Self>) -> AnyElement {
        let colors = shell_colors(cx);
        let place = |top: f32, height: f32| {
            div()
                .absolute()
                .top(px(top))
                .left_0()
                .right_0()
                .h(px(height))
        };
        match line.row {
            Row::Heading(group) => place(line.top, HEADING_HEIGHT)
                .id(ElementId::NamedInteger(
                    "palette-heading".into(),
                    group as u64,
                ))
                .test_support()
                .aria_label(group.title())
                .flex()
                .items_center()
                .pl(px(HEADING_INSET))
                .child(label(
                    &group.title(),
                    11.,
                    FontWeight::SEMIBOLD,
                    colors.palette_muted,
                ))
                .into_any_element(),
            Row::Item(index) => {
                let command = &self.commands[index];
                let position = self
                    .matched
                    .iter()
                    .position(|&matched| matched == index)
                    .unwrap_or_default();
                let selected = position == self.selected;
                let lead: AnyElement = if let CommandId::Theme(i) = command.id {
                    let tint = super::workbench::color(THEMES[i].2);
                    div()
                        .size(px(MARK))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(tint)
                        .flex()
                        .justify_center()
                        .items_center()
                        .child(div().size(px(6.)).rounded_full().bg(tint))
                        .into_any_element()
                } else {
                    match &command.mark {
                        Some(mark) => div()
                            .size(px(MARK))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_weight(FontWeight::BOLD)
                            .text_color(mark.tint)
                            .child(super::widgets::agent_initial(mark, MARK * 1.05))
                            .into_any_element(),
                        None => icon(
                            command.icon.unwrap_or(IconName::Circle),
                            13.,
                            colors.palette_muted,
                        )
                        .into_any_element(),
                    }
                };
                place(line.top, ROW_HEIGHT)
                    .id(ElementId::NamedInteger("palette-item".into(), index as u64))
                    .test_support()
                    .aria_label(command.title.clone())
                    .flex()
                    .items_center()
                    .pl(px(ROW_LEAD))
                    .pr(px(ROW_TRAIL))
                    .when(selected, |row| {
                        row.child(
                            div()
                                .id("palette-bar")
                                .test_support()
                                .absolute()
                                .top(px(BAR_TOP))
                                .h(px(BAR_HEIGHT))
                                .left(px(BAR_SIDE))
                                .right(px(BAR_SIDE))
                                .rounded(px(BAR_RADIUS))
                                .border_1()
                                .border_color(colors.palette_bar_border)
                                .bg(colors.palette_bar_fill),
                        )
                    })
                    .child(lead)
                    .child(div().w(px(AFTER_MARK)).flex_shrink_0())
                    .child(
                        label(&command.title, 13., FontWeight::BOLD, colors.palette_title)
                            .min_w_0()
                            .truncate(),
                    )
                    .child(div().w(px(AFTER_TITLE)).flex_shrink_0())
                    .child(
                        label(
                            &command.description,
                            12.,
                            FontWeight::NORMAL,
                            if selected {
                                colors.palette_bar_muted
                            } else {
                                colors.palette_muted
                            },
                        )
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                    )
                    .children(command.shortcut.map(|key| cap(key, cx)))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.hover(position, cx)
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| this.click(position, cx)))
                    .into_any_element()
            }
        }
    }
}

/// The field the query is typed in, between the key that opened the palette
/// and the number of commands the query leaves.
fn search(
    input: &Entity<InputState>,
    query: &str,
    placeholder: &str,
    count: &str,
    cx: &Context<Palette>,
) -> impl IntoElement {
    let colors = shell_colors(cx);
    div()
        .id("palette-search")
        .test_support()
        .h(px(SEARCH_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(px(SEARCH_LEAD))
        .pr(px(SEARCH_TRAIL))
        .child(icon(
            if cfg!(target_os = "windows") {
                IconName::Search
            } else {
                IconName::Command
            },
            SEARCH_KEY,
            colors.palette_accent,
        ))
        .child(div().w(px(AFTER_KEY)).flex_shrink_0())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .relative()
                .h(px(SEARCH_HEIGHT))
                .child(
                    Input::new(input)
                        .appearance(false)
                        .p_0()
                        .text_size(ui(14.))
                        .line_height(ui(SEARCH_HEIGHT)),
                )
                // The field draws no placeholder of its own: this one takes
                // the palette's color.
                .when(query.is_empty(), |field| {
                    field.child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .text_size(ui(14.))
                            .line_height(ui(SEARCH_HEIGHT))
                            .text_color(colors.palette_muted)
                            .child(placeholder.to_string()),
                    )
                }),
        )
        .child(div().w(px(BEFORE_COUNT)).flex_shrink_0())
        .child(
            div()
                .id("palette-count")
                .test_support()
                .aria_label(count.to_string())
                .flex_shrink_0()
                .h(px(COUNT_HEIGHT))
                .min_w(px(30.))
                .px(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .border_1()
                .border_color(colors.palette_badge_border)
                .child(label(
                    count,
                    11.,
                    FontWeight::NORMAL,
                    colors.palette_badge_text,
                )),
        )
}

/// The line between the field, the list and the hints.
fn rule(color: Hsla) -> Div {
    div().h(px(BORDER)).w_full().flex_shrink_0().bg(color)
}

/// The hints under the list: what the arrows, Enter and Escape do, and the
/// key that brought the palette up.
fn footer(hints: &[String; 3], cx: &Context<Palette>) -> impl IntoElement {
    let colors = shell_colors(cx);
    let hint = |text: &str| label(text, 10., FontWeight::NORMAL, colors.palette_muted);
    let dot = || label("·", 10., FontWeight::NORMAL, colors.palette_dot).px(px(3.));
    div()
        .id("palette-footer")
        .test_support()
        .h(px(FOOTER_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(px(SEARCH_LEAD))
        .pr(px(13.))
        .child(hint("\u{2191}\u{2193}"))
        .child(hint(&hints[0]))
        .child(dot())
        .child(hint("\u{23ce}"))
        .child(hint(&hints[1]))
        .child(dot())
        .child(hint("Esc"))
        .child(hint(&hints[2]))
        .child(div().flex_1())
        .child(quiet_cap(PALETTE_KEY, cx))
}

/// A key cap with a shortcut in it, in the hints under the list: a faint
/// frame around the key, with nothing behind it.
fn quiet_cap(key: &str, cx: &App) -> Div {
    let colors = shell_colors(cx);
    div()
        .w(px(HINT_KEY_WIDTH))
        .h(px(CAP_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .border_1()
        .border_color(colors.palette_badge_border)
        .child(mono(key, 10., colors.palette_badge_text, cx))
}

/// A key cap with a shortcut in it, at the end of a row.
fn cap(key: &str, cx: &App) -> Div {
    let colors = shell_colors(cx);
    div()
        .h(px(CAP_HEIGHT))
        .px(px(6.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .border_1()
        .border_color(colors.palette_cap_border)
        .bg(colors.palette_cap_fill)
        .child(mono(key, 10., colors.palette_cap_text, cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_finds_every_word_in_the_name_or_the_description() {
        let command = |title: &str, description: &str| Command {
            id: CommandId::Dashboard,
            group: Group::Workspace,
            title: title.into(),
            description: description.into(),
            shortcut: None,
            icon: None,
            mark: None,
        };
        let dashboard = command("Open the dashboard", "Usage and cost");
        // The empty query finds everything.
        assert!(matches(&dashboard, ""));
        assert!(matches(&dashboard, "  "));
        // Capital letters do not matter, and a word may end either.
        assert!(matches(&dashboard, "DASH"));
        assert!(matches(&dashboard, "usage"));
        // Every word has to be found, in either text, in any order.
        assert!(matches(&dashboard, "cost open"));
        assert!(!matches(&dashboard, "open cost settings"));
        // A word is found whole; a longer one that only begins with it is not.
        assert!(!matches(&dashboard, "dashboards"));
    }

    #[test]
    fn a_query_in_chinese_finds_its_characters() {
        let start = Command {
            id: CommandId::Agent(0),
            group: Group::Start,
            title: "启动 Shell".into(),
            description: "在当前项目里新开一个会话".into(),
            shortcut: None,
            icon: None,
            mark: None,
        };
        assert!(matches(&start, "shell"));
        assert!(matches(&start, "会话"));
        assert!(matches(&start, "启动 shell"));
        assert!(!matches(&start, "启动 codex"));
    }

    #[test]
    fn rows_follow_one_another_under_their_groups_names() {
        let command = |id: usize, group| Command {
            id: CommandId::Agent(id),
            group,
            title: String::new(),
            description: String::new(),
            shortcut: None,
            icon: None,
            mark: None,
        };
        let commands = vec![
            command(0, Group::Start),
            command(1, Group::Start),
            command(2, Group::Start),
            command(3, Group::Workspace),
            command(4, Group::Workspace),
        ];
        let lines = layout(&commands, &[0, 1, 2, 3, 4]);
        let laid_out: Vec<_> = lines.iter().map(|line| (line.row, line.top)).collect();
        assert_eq!(
            laid_out,
            [
                (Row::Heading(Group::Start), LIST_PADDING_TOP),
                (Row::Item(0), LIST_PADDING_TOP + HEADING_HEIGHT),
                (Row::Item(1), LIST_PADDING_TOP + HEADING_HEIGHT + ROW_HEIGHT),
                (
                    Row::Item(2),
                    LIST_PADDING_TOP + HEADING_HEIGHT + 2. * ROW_HEIGHT
                ),
                (
                    Row::Heading(Group::Workspace),
                    LIST_PADDING_TOP + HEADING_HEIGHT + 3. * ROW_HEIGHT + SECTION_GAP
                ),
                (
                    Row::Item(3),
                    LIST_PADDING_TOP
                        + HEADING_HEIGHT
                        + 3. * ROW_HEIGHT
                        + SECTION_GAP
                        + HEADING_HEIGHT
                ),
                (
                    Row::Item(4),
                    LIST_PADDING_TOP
                        + HEADING_HEIGHT
                        + 4. * ROW_HEIGHT
                        + SECTION_GAP
                        + HEADING_HEIGHT
                ),
            ]
        );
        assert_eq!(
            content_height(&lines),
            LIST_PADDING_TOP + 2. * HEADING_HEIGHT + 5. * ROW_HEIGHT + SECTION_GAP
        );
    }

    #[test]
    fn a_group_with_nothing_left_is_left_out() {
        let command = |id: usize, group| Command {
            id: CommandId::Agent(id),
            group,
            title: String::new(),
            description: String::new(),
            shortcut: None,
            icon: None,
            mark: None,
        };
        let commands = vec![
            command(0, Group::Start),
            command(1, Group::Workspace),
            command(2, Group::Backdrop),
        ];
        // The first group that has a match gets no gap above its name.
        let lines = layout(&commands, &[1, 2]);
        assert_eq!(lines[0].row, Row::Heading(Group::Workspace));
        assert_eq!(lines[0].top, LIST_PADDING_TOP);
        assert_eq!(lines[2].row, Row::Heading(Group::Backdrop));
        assert_eq!(
            lines[2].top,
            LIST_PADDING_TOP + HEADING_HEIGHT + ROW_HEIGHT + SECTION_GAP
        );
        assert!(layout(&commands, &[]).is_empty());
        assert_eq!(content_height(&[]), 0.);
    }

    #[test]
    fn a_row_is_scrolled_in_by_the_least_that_shows_it_whole() {
        // A row inside the window leaves the list where it is.
        assert_eq!(reveal(100., 300., 120., 40.), 100.);
        assert_eq!(reveal(100., 300., 360., 40.), 100.);
        // One above the window brings the window up to its top.
        assert_eq!(reveal(100., 300., 60., 40.), 60.);
        // One under the window brings its bottom to the window's bottom.
        assert_eq!(reveal(100., 300., 380., 40.), 120.);
        // The list never scrolls above its top.
        assert_eq!(reveal(100., 300., -20., 40.), 0.);
    }
}
