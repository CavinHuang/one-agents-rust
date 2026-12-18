//! Icons bundled with the application on top of the component library's defaults.
use gpui_kit::assets::{self, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};

icon_assets!(
    ShellIcons,
    [
        Aperture,
        Activity,
        BadgeCheck,
        CloudRain,
        Command,
        Copy,
        Grid2x2,
        Layers,
        Pencil,
        Pin,
        Radar,
        Radio,
        RotateCcwClock,
        SlidersHorizontal,
        SlidersVertical,
        Sparkles,
        Split,
        SquarePen,
        X,
        Zap
    ]
);

/// The application's asset source: the library's defaults plus the shell's icons.
#[derive(Clone, Copy, Debug, Default)]
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if let Some(bytes) = ShellIcons.load(path)? {
            return Ok(Some(bytes));
        }
        assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = assets::Assets.list(path)?;
        paths.extend(ShellIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}
