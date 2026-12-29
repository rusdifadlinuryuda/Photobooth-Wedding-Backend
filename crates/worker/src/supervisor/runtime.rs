use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::cloudinary_sweeper::CloudinarySweeper;
use crate::outbox_processor::OutboxProcessor;
use crate::pii_retention_sweeper::PiiRetentionSweeper;

/// Coordinates graceful startup and shutdown of all in-process background workers.
pub struct WorkerHandles {
    shutdown: CancellationToken,
    tasks: Vec<JoinHandle<()>>,
}

impl WorkerHandles {
    pub fn spawn(
        outbox: OutboxProcessor,
        pii: PiiRetentionSweeper,
        cloudinary: CloudinarySweeper,
        shutdown: CancellationToken,
    ) -> Self {
        let tasks = vec![
            tokio::spawn(outbox.run(shutdown.clone())),
            tokio::spawn(pii.run(shutdown.clone())),
            tokio::spawn(cloudinary.run(shutdown.clone())),
        ];
        Self { shutdown, tasks }
    }

    pub async fn shutdown_and_wait(self) {
        self.shutdown.cancel();
        for task in self.tasks {
            if let Err(e) = task.await {
                tracing::error!(error = %e, "Background worker join error");
            }
        }
    }
}
