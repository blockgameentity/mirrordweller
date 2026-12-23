//! Framed copies of screenshots: the saved choices, drawing the frame and
//! writing the files.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer, write_png};
use rune::{Cx, El, Env, Runtime, Tx};
use serde::{Deserialize, Serialize};
use vrcx_0_core::screenshots::{ScreenshotPrintInput, ScreenshotShareFacts};
use vrcx_0_host_desktop::shell_actions;

use super::print_caption::{self, HEIGHT, WIDTH};
use crate::i18n::{display, display_with};
use crate::state::State;

/// How long a toast with a button stays.
const TOAST_LIFE: std::time::Duration = std::time::Duration::from_secs(10);

pub const OPTIONS_KEY: &str = "VRCX_ScreenshotPrintOptions";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Modern,
    Classic,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum People {
    Off,
    #[default]
    Count,
    Names,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    pub style: Style,
    pub people: People,
    pub player_count: bool,
    pub stay: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { style: Style::Modern, people: People::Count, player_count: true, stay: true }
    }
}

/// What is typed for one print and not remembered.
#[derive(Debug, Clone, Default)]
pub struct Content {
    pub note: String,
    /// The names to show; `None` is everyone.
    pub people: Option<Vec<String>>,
}

pub fn options(s: &State) -> Options {
    s.features.media.print.options
}

pub fn load_options(s: &mut State) {
    s.backend.blocking(
        "media_get_print_options",
        |host| Ok::<_, String>(host.config_string(OPTIONS_KEY, "")),
        |s, result: Result<String, String>, _tx| {
            let stored = result.ok().and_then(|raw| serde_json::from_str(&raw).ok());
            if let Some(options) = stored {
                s.features.media.print.options = options;
            }
        },
    );
}

struct Frame {
    fact: ScreenshotShareFacts,
    options: Options,
    content: Content,
}

fn page(frame: &Frame, _cx: &mut Cx<Frame>) -> El {
    print_caption::view(&frame.fact, &frame.options, &frame.content, WIDTH)
}

/// Draws the frame of each picture, as base64 PNG by path. Slow; not for the
/// UI thread.
fn render(
    facts: Vec<ScreenshotShareFacts>,
    options: Options,
    content: Content,
) -> Result<HashMap<String, String>, String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let gpu = Gpu::try_new(Gpu::instance(), None)?;
    let mut renderer = Renderer::try_new(&gpu.device, OFFSCREEN_FORMAT)?;
    let (width, height) = (WIDTH as u32, HEIGHT as u32);
    let target = Offscreen::new(&gpu.device, width, height);
    let mut out = HashMap::with_capacity(facts.len());
    for fact in facts {
        let path = fact.path.clone();
        let frame = Frame { fact, options, content: content.clone() };
        let mut window = Runtime::new(frame, page, (WIDTH, HEIGHT), Env::new(true, 1.0));
        window.frame(0.0);
        renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut window);
        let pixels = target.read(&gpu.device);
        let file = std::env::temp_dir().join(format!(
            "vrcx-print-{}-{}.png",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        write_png(&file, width, height, &pixels).map_err(|error| error.to_string())?;
        let encoded = shell_actions::file_base64(&file.to_string_lossy());
        let _ = std::fs::remove_file(&file);
        out.insert(path, encoded.map_err(|error| error.to_string())?);
    }
    Ok(out)
}

pub async fn captions(
    facts: Vec<ScreenshotShareFacts>,
    options: Options,
    content: Content,
) -> Result<HashMap<String, String>, String> {
    tokio::task::spawn_blocking(move || render(facts, options, content))
        .await
        .map_err(|error| error.to_string())?
}

fn failed(s: &mut State, reason: &str) {
    s.ui
        .toasts
        .error(display_with("view.tools.screenshot_print.failed", &[("reason", reason)]));
}

/// The framed picture to the clipboard.
pub fn copy(s: &mut State, path: &str) {
    copy_with(s, path.to_owned(), Content::default());
}

pub fn copy_with(s: &mut State, path: String, content: Content) {
    let options = options(s);
    s.backend.call(
        "app__copy_screenshot_print",
        move |host| async move {
            let facts = host
                .screenshots()
                .share_facts(std::slice::from_ref(&path))
                .map_err(|error| error.to_string())?;
            let mut drawn = captions(facts, options, content).await?;
            let Some(caption) = drawn.remove(&path) else { return Ok(false) };
            host.screenshots()
                .copy_print(&ScreenshotPrintInput { path, caption })
                .map_err(|error| error.to_string())?;
            Ok::<_, String>(true)
        },
        |s, result, _tx| match result {
            Ok(true) => s.ui.toasts.success(display("view.tools.screenshot_print.copied")),
            Ok(false) => {}
            Err(error) => failed(s, &error),
        },
    );
}

/// Where framed pictures go: one file, or a folder for several.
enum Target {
    File(PathBuf),
    Folder(PathBuf),
}

fn write(s: &mut State, paths: Vec<String>, content: Content, target: Target) {
    let options = options(s);
    s.backend.call(
        "app__save_screenshot_prints",
        move |host| async move {
            let facts =
                host.screenshots().share_facts(&paths).map_err(|error| error.to_string())?;
            let mut drawn = captions(facts, options, content).await?;
            let items: Vec<ScreenshotPrintInput> = paths
                .into_iter()
                .filter_map(|path| {
                    let caption = drawn.remove(&path)?;
                    Some(ScreenshotPrintInput { path, caption })
                })
                .collect();
            let screenshots = host.screenshots();
            match target {
                Target::File(file) => {
                    let Some(item) = items.first() else { return Ok((0, String::new())) };
                    host.register_host_file_access(&file);
                    screenshots.save_print(item, &file).map_err(|error| error.to_string())?;
                    Ok((1, file.to_string_lossy().into_owned()))
                }
                Target::Folder(folder) => screenshots
                    .save_prints_to_folder(&items, &folder)
                    .map(|saved| {
                        let first = saved.first().map(|path| path.to_string_lossy().into_owned());
                        (saved.len(), first.unwrap_or_default())
                    })
                    .map_err(|error| error.to_string()),
            }
        },
        |s, result: Result<(usize, String), String>, _tx| match result {
            Ok((0, _)) => {}
            Ok((count, first)) => s.ui.toasts.action(
                display_with("view.tools.screenshot_print.saved", &[("count", &count.to_string())]),
                display("dialog.screenshot_metadata.open_folder"),
                TOAST_LIFE,
                move |s: &mut State, _tx| super::actions::open_folder(s, &first),
            ),
            Err(error) => failed(s, &error),
        },
    );
}

/// Asks where to, then saves the framed pictures.
pub fn save(s: &mut State, paths: Vec<String>, content: Content, tx: &mut Tx) {
    let [only] = paths.as_slice() else {
        let options = crate::features::desktop::dialog_options("", None, &[]);
        crate::features::desktop::pick_folder(tx, options, move |s, folder, _tx| {
            if let Some(folder) = folder {
                write(s, paths, content, Target::Folder(folder));
            }
        });
        return;
    };
    let Some(host) = s.backend.host() else { return };
    let name = host.screenshots().print_file_name(only);
    let options =
        crate::features::desktop::dialog_options("", Some(&name), &[("PNG", &["png"])]);
    crate::features::desktop::save_file(tx, options, move |s, file, _tx| {
        if let Some(file) = file {
            write(s, paths, content, Target::File(file));
        }
    });
}
