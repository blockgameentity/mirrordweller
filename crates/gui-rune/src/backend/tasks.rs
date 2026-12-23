//! The task executor the runtime spawns its background work on.

use std::future::Future;

use tokio::runtime::{Handle, RuntimeFlavor};
use vrcx_0_application_core::{
    RuntimeTask, RuntimeTaskExecutor, RuntimeTaskHandle, TaskJoinFuture, TokioTaskHandle,
};

pub(super) struct Executor(pub Handle);

impl RuntimeTaskExecutor for Executor {
    fn spawn(&self, task: RuntimeTask) -> Box<dyn RuntimeTaskHandle> {
        Box::new(TokioTaskHandle::new(self.0.spawn(task), join))
    }
}

fn join(future: TaskJoinFuture<'_>) -> Option<bool> {
    block_on(future)
}

/// Waits for `future` from a worker thread or from outside the runtime.
///
/// A current-thread runtime would deadlock, so that case gives up.
fn block_on<F: Future>(future: F) -> Option<F::Output> {
    match Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == RuntimeFlavor::MultiThread => {
            Some(tokio::task::block_in_place(|| handle.block_on(future)))
        }
        Ok(_) => None,
        Err(_) => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()
            .map(|runtime| runtime.block_on(future)),
    }
}
