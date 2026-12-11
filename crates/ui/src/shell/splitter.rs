//! Sidebar layout rules. Every number here was measured on One on 2026-12-11
//! at interface scale 100%, so the sidebar behaves the same way.

/// Width of the compact rail.
pub const RAIL_WIDTH: f32 = 56.;
/// Share of the window the sidebar takes unless the user dragged it.
pub const DEFAULT_RATIO: f32 = 0.2;
/// Narrowest the full sidebar can be dragged.
pub const MIN_WIDTH: f32 = 220.;
/// Widest the sidebar can be dragged, and the widest the default ratio grows to.
pub const MAX_WIDTH: f32 = 560.;
/// Releasing the divider left of this position collapses into the rail.
pub const RAIL_SNAP_X: f32 = 145.;
/// Releasing the divider this close to the default width restores the default.
pub const DEFAULT_SNAP_DISTANCE: f32 = 7.;
/// Below this width the navigation buttons drop their shortcut hint.
pub const HINT_MIN_WIDTH: f32 = 300.;
/// Below this width the section header drops its session count.
pub const SESSION_COUNT_MIN_WIDTH: f32 = 264.;
/// Below this width the new-session button shows only its icon.
pub const NEW_LABEL_MIN_WIDTH: f32 = 232.;

/// How the sidebar is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarMode {
    Hidden,
    /// The compact icon rail.
    Rail,
    Full,
}

/// How the full sidebar picks its width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SidebarWidth {
    /// A fixed share of the window.
    Default,
    /// A width the user dragged to.
    Custom(f32),
}

/// What the divider promises while it is being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragHint {
    /// Releasing collapses the sidebar into the rail.
    SnapRail,
    /// Releasing restores the default width.
    SnapDefault,
}

/// Which labels the sidebar is too narrow to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Density {
    pub show_hint: bool,
    pub show_session_count: bool,
    pub show_new_label: bool,
}

impl Density {
    pub fn at(width: f32) -> Self {
        Self {
            show_hint: width >= HINT_MIN_WIDTH,
            show_session_count: width >= SESSION_COUNT_MIN_WIDTH,
            show_new_label: width >= NEW_LABEL_MIN_WIDTH,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidebarLayout {
    pub mode: SidebarMode,
    pub width: SidebarWidth,
}

impl SidebarLayout {
    pub const DEFAULT: Self = Self {
        mode: SidebarMode::Full,
        width: SidebarWidth::Default,
    };

    /// Points the sidebar occupies in a window of the given width.
    pub fn resolve(&self, window_width: f32) -> f32 {
        match self.mode {
            SidebarMode::Hidden => 0.,
            SidebarMode::Rail => RAIL_WIDTH.min(window_width),
            SidebarMode::Full => match self.width {
                SidebarWidth::Default => (window_width * DEFAULT_RATIO)
                    .min(MAX_WIDTH)
                    .min(window_width),
                SidebarWidth::Custom(width) => width.clamp(MIN_WIDTH, MAX_WIDTH).min(window_width),
            },
        }
    }

    /// The title bar button: hide the sidebar, or bring back the full sidebar.
    pub fn toggle_visibility(&mut self) {
        self.mode = match self.mode {
            SidebarMode::Hidden => SidebarMode::Full,
            _ => SidebarMode::Hidden,
        };
    }

    /// A click on the divider: switch between the full sidebar and the rail.
    pub fn toggle_rail(&mut self) {
        self.mode = match self.mode {
            SidebarMode::Rail => SidebarMode::Full,
            _ => SidebarMode::Rail,
        };
    }

    /// The width to show while the pointer is at `x`.
    pub fn drag_width(&self, x: f32, window_width: f32) -> f32 {
        x.clamp(MIN_WIDTH, MAX_WIDTH).min(window_width)
    }

    /// What a release at `x` would do, when it is not a plain custom width.
    pub fn drag_hint(&self, x: f32, window_width: f32) -> Option<DragHint> {
        if x < RAIL_SNAP_X {
            Some(DragHint::SnapRail)
        } else if (x - window_width * DEFAULT_RATIO).abs() <= DEFAULT_SNAP_DISTANCE {
            Some(DragHint::SnapDefault)
        } else {
            None
        }
    }

    /// Apply a release of the divider at `x`.
    pub fn release(&mut self, x: f32, window_width: f32) {
        match self.drag_hint(x, window_width) {
            Some(DragHint::SnapRail) => self.mode = SidebarMode::Rail,
            Some(DragHint::SnapDefault) => {
                self.mode = SidebarMode::Full;
                self.width = SidebarWidth::Default;
            }
            None => {
                self.mode = SidebarMode::Full;
                self.width = SidebarWidth::Custom(x.clamp(MIN_WIDTH, MAX_WIDTH));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: f32 = 1826.;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn default_takes_a_fifth_of_the_window() {
        assert!(close(SidebarLayout::DEFAULT.resolve(WINDOW), 365.2));
    }

    #[test]
    fn a_very_wide_window_does_not_get_a_very_wide_sidebar() {
        assert!(close(SidebarLayout::DEFAULT.resolve(4000.), MAX_WIDTH));
    }

    #[test]
    fn hidden_and_rail_have_fixed_widths() {
        let mut layout = SidebarLayout::DEFAULT;
        layout.toggle_visibility();
        assert_eq!(layout.mode, SidebarMode::Hidden);
        assert_eq!(layout.resolve(WINDOW), 0.);
        layout.toggle_rail();
        assert_eq!(layout.mode, SidebarMode::Rail);
        assert_eq!(layout.resolve(WINDOW), RAIL_WIDTH);
    }

    #[test]
    fn showing_the_sidebar_again_keeps_the_width_the_user_chose() {
        let mut layout = SidebarLayout::DEFAULT;
        layout.release(400., WINDOW);
        layout.toggle_visibility();
        layout.toggle_visibility();
        assert_eq!(layout.mode, SidebarMode::Full);
        assert_eq!(layout.width, SidebarWidth::Custom(400.));
    }

    #[test]
    fn the_sidebar_never_outgrows_its_window() {
        let mut layout = SidebarLayout::DEFAULT;
        assert!(close(layout.resolve(40.), 8.));
        layout.toggle_rail();
        assert_eq!(layout.resolve(40.), 40.);
        layout.toggle_rail();
        layout.release(300., WINDOW);
        assert_eq!(layout.resolve(100.), 100.);
    }

    #[test]
    fn a_release_is_clamped_to_the_drag_range() {
        let mut layout = SidebarLayout::DEFAULT;
        layout.release(900., WINDOW);
        assert_eq!(layout.width, SidebarWidth::Custom(MAX_WIDTH));
        layout.release(200., WINDOW);
        assert_eq!(layout.width, SidebarWidth::Custom(MIN_WIDTH));
    }

    #[test]
    fn releasing_left_of_the_snap_point_collapses_into_the_rail() {
        let mut layout = SidebarLayout::DEFAULT;
        layout.release(144., WINDOW);
        assert_eq!(layout.mode, SidebarMode::Rail);
        layout.toggle_rail();
        assert_eq!(layout.mode, SidebarMode::Full);
    }

    #[test]
    fn releasing_near_the_default_width_restores_the_default() {
        let mut layout = SidebarLayout::DEFAULT;
        layout.release(460., WINDOW);
        layout.release(371., WINDOW);
        assert_eq!(layout.width, SidebarWidth::Default);
        layout.release(359., WINDOW);
        assert_eq!(layout.width, SidebarWidth::Default);
        layout.release(373., WINDOW);
        assert_eq!(layout.width, SidebarWidth::Custom(373.));
        layout.release(357., WINDOW);
        assert_eq!(layout.width, SidebarWidth::Custom(357.));
    }

    #[test]
    fn drag_hints_match_what_a_release_does() {
        let layout = SidebarLayout::DEFAULT;
        assert_eq!(layout.drag_hint(120., WINDOW), Some(DragHint::SnapRail));
        assert_eq!(layout.drag_hint(370., WINDOW), Some(DragHint::SnapDefault));
        assert_eq!(layout.drag_hint(300., WINDOW), None);
    }

    #[test]
    fn dragging_shows_a_width_inside_the_drag_range() {
        let layout = SidebarLayout::DEFAULT;
        assert_eq!(layout.drag_width(100., WINDOW), MIN_WIDTH);
        assert_eq!(layout.drag_width(300., WINDOW), 300.);
        assert_eq!(layout.drag_width(900., WINDOW), MAX_WIDTH);
    }

    #[test]
    fn labels_drop_as_the_sidebar_narrows() {
        assert_eq!(
            Density::at(365.),
            Density {
                show_hint: true,
                show_session_count: true,
                show_new_label: true,
            }
        );
        assert_eq!(
            Density::at(280.),
            Density {
                show_hint: false,
                show_session_count: true,
                show_new_label: true,
            }
        );
        assert_eq!(
            Density::at(250.),
            Density {
                show_hint: false,
                show_session_count: false,
                show_new_label: true,
            }
        );
        assert_eq!(
            Density::at(220.),
            Density {
                show_hint: false,
                show_session_count: false,
                show_new_label: false,
            }
        );
    }
}
