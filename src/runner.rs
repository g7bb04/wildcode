use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    Compile,
    Upload,
    CoreInstall,
    CliInstall,
}

impl TaskKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Compile => "编译",
            Self::Upload => "上传",
            Self::CoreInstall => "安装 ESP32 开发支持",
            Self::CliInstall => "安装 Arduino CLI",
        }
    }
}

/// Which stage of a task is currently executing.
///
/// An upload run is really two stages back to back: `arduino-cli compile`
/// first, then `arduino-cli upload`. The UI reports them separately so the
/// status text always matches what is actually happening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskPhase {
    /// Sketch compilation (the first stage of every run).
    Compiling,
    /// Flashing the compiled binary over the serial port.
    Uploading,
}

impl TaskPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Compiling => "编译",
            Self::Uploading => "上传",
        }
    }
}

pub struct Runner {
    pub id: u64,
    pub kind: TaskKind,
    pub cancel: Arc<AtomicBool>,
    pub started: Instant,
}

impl Runner {
    pub fn new(id: u64, kind: TaskKind, cancel: Arc<AtomicBool>) -> Self {
        Self {
            id,
            kind,
            cancel,
            started: Instant::now(),
        }
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn elapsed_seconds(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    pub fn elapsed_seconds_f64(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }
}
