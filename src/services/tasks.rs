use gpui_kit::{App, Global, Task};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::platform::clock::Instant;

use crate::{ids::TaskId, time::AppTimestamp};

/// Cap on retained task records; the newest are kept.
const MAX_TASKS: usize = 200;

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

fn is_shutdown_requested() -> bool {
    SHUTDOWN_REQUESTED.load(Ordering::SeqCst)
}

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

fn start(id: TaskId, label: String, progress: TaskProgress, cx: &mut App) {
    tracing::info!(
        target: "gpui_starter::tasks",
        task_id = %id,
        task_label = %label,
        progress = ?progress,
        active_tasks_before = active_count(cx),
        "background task starting"
    );
    let registry = cx.default_global::<TaskRegistry>();
    registry.tasks.insert(
        0,
        BackgroundTask {
            id,
            label,
            status: TaskStatus::Running,
            progress,
            started_at: AppTimestamp::now(),
            finished_at: None,
            error: None,
        },
    );
    registry.tasks.truncate(MAX_TASKS);
    tracing::debug!(
        target: "gpui_starter::tasks",
        task_id = %id,
        active_tasks = active_count(cx),
        "background task registered"
    );
}

fn update_progress(id: TaskId, progress: TaskProgress, cx: &mut App) {
    mutate_task(id, cx, |task| {
        task.progress = progress;
        task.status = TaskStatus::Running;
    });
}

fn succeed(id: TaskId, cx: &mut App) {
    mutate_task(id, cx, |task| {
        task.status = TaskStatus::Succeeded;
        task.progress = TaskProgress::Percent(100);
        task.finished_at = Some(AppTimestamp::now());
        task.error = None;
    });
}

fn fail(id: TaskId, error: String, cx: &mut App) {
    mutate_task(id, cx, |task| {
        task.status = TaskStatus::Failed;
        task.finished_at = Some(AppTimestamp::now());
        task.error = Some(error);
    });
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

fn mutate_task(id: TaskId, cx: &mut App, mutate: impl FnOnce(&mut BackgroundTask)) {
    let registry = cx.default_global::<TaskRegistry>();
    if let Some(task) = registry.tasks.iter_mut().find(|task| task.id == id) {
        mutate(task);
        tracing::debug!(
            target: "gpui_starter::tasks",
            task_id = %id,
            status = ?task.status,
            progress = ?task.progress,
            finished = task.finished_at.is_some(),
            "background task mutated"
        );
    }
}
