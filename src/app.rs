//! 应用状态机：分发输入、轮询后台线程、切换屏幕。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, Modifiers, ViewportCommand};

use slice_core::config::{self, Config};
use slice_core::detect::{Job, detect};
use slice_core::merge::Verified;
use slice_core::paste::parse_clipboard;
use slice_core::size;
use slice_core::task::{self, JobKind, JobSummary, WorkerHandle, WorkerMsg};
use slice_core::{Phase, SliceError};

use crate::platform::{self, RootInfo};
use crate::ui::{self, Layout, screens, theme, titlebar, toast::Toast};

const SAVE_DELAY: f64 = 0.3;
const BROKEN_CONFIG: &str = "config.toml 格式有误，已临时使用默认设置";

pub enum Screen {
    Idle,
    Confirm(Vec<Job>),
    Working(Box<Working>),
    Done(Box<Done>),
    Error(SliceError),
}

pub struct Working {
    /// 第几次启动队列，用来让进度条动画从 0 开始。
    pub run: u64,
    pub job_index: usize,
    pub job_total: usize,
    pub kind: JobKind,
    pub name: String,
    pub total_bytes: u64,
    pub done_bytes: u64,
    pub part_index: u32,
    pub part_total: u32,
    pub started: Instant,
    sample_at: Instant,
    sample_bytes: u64,
    /// 字节/秒（指数移动平均）。
    pub speed: Option<f64>,
    finished: Vec<JobSummary>,
}

impl Working {
    fn sample_speed(&mut self) {
        let dt = self.sample_at.elapsed();
        if dt < Duration::from_millis(250) {
            return;
        }
        let now = self.done_bytes.saturating_sub(self.sample_bytes) as f64 / dt.as_secs_f64();
        self.speed = Some(self.speed.map_or(now, |old| 0.3 * now + 0.7 * old));
        self.sample_at = Instant::now();
        self.sample_bytes = self.done_bytes;
    }
}

pub struct Done {
    pub last: JobSummary,
    pub jobs: usize,
    pub total_bytes: u64,
    pub elapsed: Duration,
    /// 没经过校验的拼装任务数。
    pub unverified: usize,
}

pub struct SettingsState {
    pub number: String,
    /// 0 = MB，1 = GB。
    pub unit: usize,
    /// 磁盘上现有的分片大小，输入无效时退回它。
    saved_chunk: String,
    pub invalid: bool,
    dirty_since: Option<f64>,
}

pub const UNITS: [&str; 2] = ["MB", "GB"];

impl SettingsState {
    fn new(chunk: &str) -> Self {
        let bytes = size::parse(chunk).unwrap_or(100 * size::MB);
        let typed_gb = chunk
            .trim()
            .to_ascii_lowercase()
            .trim_end_matches("ib")
            .trim_end_matches('b')
            .ends_with('g');
        let unit = usize::from(typed_gb);
        let factor = if unit == 1 { size::GB } else { size::MB };
        let mut number = format!("{:.6}", bytes as f64 / factor as f64);
        number.truncate(number.trim_end_matches('0').trim_end_matches('.').len());
        Self {
            number,
            unit,
            saved_chunk: chunk.to_string(),
            invalid: false,
            dirty_since: None,
        }
    }
}

/// 界面上的操作，由各屏幕发出、由 `SliceApp` 执行。
pub enum Action {
    ChooseFiles,
    ContinueSplit,
    OpenSettings,
    CloseSettings,
    /// 分片大小输入框或单位被改动。
    ChunkEdited,
    /// 其他设置项被改动。
    SettingChanged,
    OpenConfig,
    OpenRoot,
    OpenResult,
    Cancel,
    Back,
    Minimize,
    Close,
    StartDrag,
}

pub struct SliceApp {
    pub screen: Screen,
    pub settings: Option<SettingsState>,
    pub config: Config,
    pub root: RootInfo,
    pub toast: Toast,
    pub hover: ui::HoverCache,
    worker: Option<WorkerHandle>,
    pending_close: bool,
    initial: Vec<PathBuf>,
    open_dialog: bool,
    input_frame: Option<u64>,
    runs: u64,
}

impl SliceApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial: Vec<PathBuf>) -> Self {
        ui::fonts::install(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx);
        let root = platform::app_root();
        if root.fallback.is_some() {
            let _ = std::fs::create_dir_all(&root.path);
        }
        let loaded = config::load(&root.path);
        let mut toast = Toast::default();
        if loaded.broken {
            toast.show(BROKEN_CONFIG);
        }
        Self {
            screen: Screen::Idle,
            settings: None,
            config: loaded.config,
            root,
            toast,
            hover: ui::HoverCache::default(),
            worker: None,
            pending_close: false,
            initial,
            open_dialog: false,
            input_frame: None,
            runs: 0,
        }
    }

    pub fn working(&self) -> bool {
        matches!(self.screen, Screen::Working(_))
    }

    fn reload_config(&mut self) {
        let loaded = config::load(&self.root.path);
        if loaded.broken {
            self.toast.show(BROKEN_CONFIG);
        }
        self.config = loaded.config;
    }

    /// 四种输入方式都汇到这里。
    fn handle_paths(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if self.working() {
            self.toast.show("请等当前任务完成");
            return;
        }
        self.close_settings();
        self.reload_config();
        let found = match detect(&paths) {
            Ok(found) => found,
            Err(e) => {
                self.screen = Screen::Error(e);
                return;
            }
        };
        if let Some(notice) = found.notice {
            self.toast.show(notice);
        }
        let jobs = self.drop_small_files(found.jobs);
        let chunk = self.config.chunk_bytes();
        if jobs.is_empty() {
            self.screen = Screen::Idle;
        } else if jobs.iter().any(|j| {
            matches!(j, Job::Split { size, .. } if size.div_ceil(chunk) > self.config.confirm_parts_over)
        }) {
            self.screen = Screen::Confirm(jobs);
        } else {
            self.start(ctx, jobs);
        }
    }

    /// 不超过分片大小的文件不用切，从队列里拿掉并提示。
    fn drop_small_files(&mut self, mut jobs: Vec<Job>) -> Vec<Job> {
        let chunk = self.config.chunk_bytes();
        let before = jobs.len();
        jobs.retain(|j| !matches!(j, Job::Split { size, .. } if *size <= chunk));
        if jobs.len() < before {
            self.toast
                .show(SliceError::NoNeedToSplit { limit: chunk }.to_string());
        }
        jobs
    }

    fn start(&mut self, ctx: &egui::Context, jobs: Vec<Job>) {
        let Some(first) = jobs.first() else {
            self.screen = Screen::Idle;
            return;
        };
        self.runs += 1;
        let working = Working {
            run: self.runs,
            job_index: 0,
            job_total: jobs.len(),
            kind: match first {
                Job::Split { .. } => Phase::Splitting,
                Job::Merge(_) => Phase::Merging,
            },
            name: first.display_name(),
            total_bytes: 0,
            done_bytes: 0,
            part_index: 1,
            part_total: 0,
            started: Instant::now(),
            sample_at: Instant::now(),
            sample_bytes: 0,
            speed: None,
            finished: Vec::new(),
        };
        let repaint = ctx.clone();
        self.worker = Some(task::spawn(
            jobs,
            self.config.clone(),
            self.root.path.clone(),
            move || repaint.request_repaint(),
        ));
        self.screen = Screen::Working(Box::new(working));
    }

    fn poll_worker(&mut self, ctx: &egui::Context) {
        let Some(worker) = &self.worker else { return };
        let messages: Vec<WorkerMsg> = worker.rx.try_iter().collect();
        for msg in messages {
            let Screen::Working(w) = &mut self.screen else {
                break;
            };
            match msg {
                WorkerMsg::JobStarted {
                    job_index,
                    job_total,
                    kind,
                    display_name,
                    total_bytes,
                    part_total,
                } => {
                    w.job_index = job_index;
                    w.job_total = job_total;
                    w.kind = kind;
                    w.name = display_name;
                    w.total_bytes = total_bytes;
                    w.part_total = part_total;
                    w.part_index = 1;
                    w.done_bytes = 0;
                    w.sample_bytes = 0;
                    w.sample_at = Instant::now();
                    w.started = Instant::now();
                    w.speed = None;
                }
                WorkerMsg::Tick(t) => {
                    w.done_bytes = t.done_bytes;
                    w.total_bytes = t.total_bytes;
                    w.part_index = t.part_index;
                    w.part_total = t.part_total;
                    w.sample_speed();
                }
                WorkerMsg::JobFinished(summary) => w.finished.push(summary),
                WorkerMsg::JobFailed(e) => {
                    self.worker = None;
                    if matches!(e, SliceError::NoNeedToSplit { .. }) {
                        self.toast.show(e.to_string());
                        self.screen = Screen::Idle;
                    } else {
                        self.screen = Screen::Error(e);
                    }
                }
                WorkerMsg::Cancelled => {
                    self.worker = None;
                    self.screen = Screen::Idle;
                    self.toast.show("已取消");
                }
                WorkerMsg::AllDone => {
                    let finished = std::mem::take(&mut w.finished);
                    self.worker = None;
                    self.finish(finished);
                }
            }
        }
        if self.pending_close && self.worker.is_none() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn finish(&mut self, mut finished: Vec<JobSummary>) {
        let jobs = finished.len();
        let total_bytes = finished.iter().map(|s| s.total_bytes).sum();
        let elapsed = finished.iter().map(|s| s.elapsed).sum();
        let unverified = finished
            .iter()
            .filter(|s| matches!(s.verified, Some(Verified::NoManifest | Verified::Disabled)))
            .count();
        let Some(last) = finished.pop() else {
            self.screen = Screen::Idle;
            return;
        };
        if self.config.open_folder_when_done && !self.pending_close {
            open_result(&last);
        }
        self.screen = Screen::Done(Box::new(Done {
            last,
            jobs,
            total_bytes,
            elapsed,
            unverified,
        }));
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if let Some(worker) = &self.worker {
            worker.cancel();
            self.pending_close = true;
            self.toast.show("正在取消并清理…");
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        } else {
            self.save_settings_now();
        }
    }

    fn open_settings(&mut self) {
        if self.working() || self.settings.is_some() {
            return;
        }
        self.reload_config();
        self.settings = Some(SettingsState::new(&self.config.chunk_size));
    }

    fn close_settings(&mut self) {
        self.save_settings_now();
        self.settings = None;
    }

    fn save_settings_now(&mut self) {
        let Some(s) = &mut self.settings else { return };
        if s.dirty_since.take().is_none() {
            return;
        }
        match config::save(&self.root.path, &self.config) {
            Ok(()) => {
                s.saved_chunk = self.config.chunk_size.clone();
                self.toast.show("已保存");
            }
            Err(e) => self.toast.show(format!(
                "无法保存设置：{}",
                slice_core::error::describe_io(&e)
            )),
        }
    }

    fn autosave(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let due = self
            .settings
            .as_ref()
            .and_then(|s| s.dirty_since)
            .map(|t| t + SAVE_DELAY - now);
        match due {
            Some(wait) if wait <= 0.0 => self.save_settings_now(),
            Some(wait) => ctx.request_repaint_after(Duration::from_secs_f64(wait)),
            None => {}
        }
    }

    fn chunk_edited(&mut self, now: f64) {
        let Some(s) = &mut self.settings else { return };
        s.number.retain(|c| c.is_ascii_digit() || c == '.');
        let text = format!("{}{}", s.number, UNITS[s.unit]);
        if size::parse(&text).is_some_and(|b| b >= config::MIN_CHUNK) {
            s.invalid = false;
            self.config.chunk_size = text;
            s.dirty_since = Some(now);
        } else {
            s.invalid = true;
            self.config.chunk_size = s.saved_chunk.clone();
        }
    }

    /// 拖入、粘贴、快捷键。
    fn handle_inputs(&mut self, ctx: &egui::Context) {
        // egui 一帧内可能跑两遍，输入事件只处理一次。
        let frame = ctx.cumulative_frame_nr();
        if self.input_frame == Some(frame) {
            return;
        }
        self.input_frame = Some(frame);

        let initial = std::mem::take(&mut self.initial);
        self.handle_paths(ctx, initial);

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        self.handle_paths(ctx, dropped);

        let typing = ctx.text_edit_focused();
        let pasted = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Paste(text) => Some(text.clone()),
                _ => None,
            })
        });
        if let Some(text) = pasted.filter(|_| !typing) {
            let paths = parse_clipboard(&text);
            if paths.is_empty() {
                self.toast.show("剪贴板中没有有效的文件路径");
            } else {
                self.handle_paths(ctx, paths);
            }
        }

        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) && !self.working() {
            self.open_dialog = true;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if self.settings.is_some() {
                self.close_settings();
            } else if let Some(worker) = &self.worker {
                worker.cancel();
            } else {
                self.screen = Screen::Idle;
            }
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::ChooseFiles => self.open_dialog = true,
            Action::ContinueSplit => {
                if let Screen::Confirm(jobs) = std::mem::replace(&mut self.screen, Screen::Idle) {
                    self.reload_config();
                    let jobs = self.drop_small_files(jobs);
                    self.start(ctx, jobs);
                }
            }
            Action::OpenSettings => self.open_settings(),
            Action::CloseSettings => self.close_settings(),
            Action::ChunkEdited => {
                let now = ctx.input(|i| i.time);
                self.chunk_edited(now);
                ctx.request_repaint();
            }
            Action::SettingChanged => {
                let now = ctx.input(|i| i.time);
                if let Some(s) = &mut self.settings {
                    s.dirty_since = Some(now);
                }
                ctx.request_repaint();
            }
            Action::OpenConfig => {
                self.save_settings_now();
                let path = config::path_in(&self.root.path);
                if !path.exists() {
                    let _ = config::save(&self.root.path, &self.config);
                }
                platform::open_file(&path);
            }
            Action::OpenRoot => {
                let _ = std::fs::create_dir_all(&self.root.path);
                platform::open_dir(&self.root.path);
            }
            Action::OpenResult => {
                if let Screen::Done(done) = &self.screen {
                    open_result(&done.last);
                }
            }
            Action::Cancel => {
                if let Some(worker) = &self.worker {
                    worker.cancel();
                }
            }
            Action::Back => self.screen = Screen::Idle,
            Action::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            Action::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
            Action::StartDrag => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
        }
    }

    fn choose_files(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !std::mem::take(&mut self.open_dialog) {
            return;
        }
        let picked = rfd::FileDialog::new()
            .set_title("选择要切割或拼装的文件")
            .set_parent(frame)
            .pick_files();
        if let Some(paths) = picked {
            self.handle_paths(ctx, paths);
        }
        ctx.request_repaint();
    }
}

fn open_result(summary: &JobSummary) {
    match summary.kind {
        Phase::Splitting => platform::open_dir(&summary.out_dir),
        Phase::Merging => platform::reveal(&summary.main_file),
    }
}

impl eframe::App for SliceApp {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        if cfg!(target_os = "macos") {
            [1.0; 4]
        } else {
            [0.0; 4]
        }
    }

    /// 窗口最小化时也会调用，所以后台消息和关闭请求在这里处理。
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker(ctx);
        self.handle_close(ctx);
        self.autosave(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_inputs(&ctx);

        let layout = Layout::new(ui.max_rect());
        #[cfg(not(target_os = "macos"))]
        {
            let r = layout.window.shrink(0.5);
            ui.painter()
                .rect_filled(r, egui::CornerRadius::same(10), theme::BG);
            ui.painter().rect_stroke(
                r,
                egui::CornerRadius::same(10),
                egui::Stroke::new(1.0, theme::WINDOW_BORDER),
                egui::StrokeKind::Inside,
            );
        }

        let mut actions = Vec::new();
        titlebar::show(ui, &layout, self, &mut actions);
        screens::show(ui, &layout, self, &mut actions);
        for action in actions {
            self.apply(&ctx, action);
        }
        self.choose_files(&ctx, frame);
        self.toast.paint(&ctx, &layout);
    }

    /// 从菜单退出（比如 macOS 的 ⌘Q）时也要清理没做完的输出。
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(mut worker) = self.worker.take() {
            worker.cancel_and_wait();
        }
        self.save_settings_now();
    }
}
