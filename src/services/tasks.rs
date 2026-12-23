use gpui_kit::{App, Global, Task};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::platform::clock::Instant;

use crate::{ids::TaskId, time::AppTimestamp};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskProgress {
    Indeterminate,
    Percent(u8),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackgroundTask {
    pub id: TaskId,
    pub label: String,
    pub status: TaskStatus,
    pub progress: TaskProgress,
    pub started_at: AppTimestamp,
    pub finished_at: Option<AppTimestamp>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct TaskRegistry {
    pub tasks: Vec<BackgroundTask>,
}

impl Global for TaskRegistry {}

static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);

fn request_shutdown() {
    SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);
}

pub fn initialize(cx: &mut App) {
    cx.set_global(TaskRegistry::default());
}

pub fn active_count(cx: &App) -> usize {
    cx.try_global::<TaskRegistry>()
        .map(|state| {
            state
                .tasks
                .iter()
                .filter(|task| matches!(task.status, TaskStatus::Queued | TaskStatus::Running))
                .count()
        })
        .unwrap_or(0)
}

fn force_cancel_remaining(cx: &mut App) {
    let registry = cx.default_global::<TaskRegistry>();
    let mut changed = false;
    for task in &mut registry.tasks {
        if matches!(task.status, TaskStatus::Queued | TaskStatus::Running) {
            task.status = TaskStatus::Cancelled;
            task.finished_at = Some(AppTimestamp::now());
            task.error = Some("cancelled during app shutdown (drain timeout)".to_string());
            changed = true;
        }
    }
    if changed {
        tracing::info!(
            target: "gpui_starter::tasks",
            "force-cancelled remaining tasks after drain timeout"
        );
    }
}

pub fn drain_with_timeout(timeout: Duration, cx: &mut App) -> Task<()> {
    request_shutdown();

    cx.spawn(async move |cx| {
        let start = Instant::now();
        loop {
            let active = cx.update(|cx| active_count(cx));
            if active == 0 {
                tracing::info!(
                    target: "gpui_starter::tasks",
                    "all background tasks drained cooperatively"
                );
                return;
            }
            if start.elapsed() >= timeout {
                tracing::warn!(
                    target: "gpui_starter::tasks",
                    elapsed_ms = start.elapsed().as_millis() as u64,
                    remaining = active,
                    "drain deadline exceeded, force-cancelling remaining tasks"
                );
                cx.update(force_cancel_remaining);
                return;
            }
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
        }
    })
}

