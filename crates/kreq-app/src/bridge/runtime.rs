// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::Context;
use std::future::Future;
use std::sync::Arc;
use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;

/// Wrapper around a multi-threaded Tokio runtime for running `kreq-core` async operations
/// without blocking the GPUI UI thread.
#[derive(Clone)]
pub struct TokioRuntime {
    runtime: Arc<Runtime>,
}

impl TokioRuntime {
    pub fn new() -> std::io::Result<Self> {
        let workers = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 4))
            .unwrap_or(4);
        let runtime = Builder::new_multi_thread()
            .worker_threads(workers)
            .max_blocking_threads(8)
            .enable_all()
            .thread_name("kreq-tokio")
            .build()?;
        Ok(Self {
            runtime: Arc::new(runtime),
        })
    }

    pub fn spawn<F>(&self, future: F) -> JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.runtime.spawn(future)
    }

    pub fn spawn_to_gpui<V, T, Fut, Cb>(
        &self,
        cx: &mut Context<V>,
        future: Fut,
        on_complete: Cb,
    ) where
        V: 'static,
        T: Send + 'static,
        Fut: Future<Output = T> + Send + 'static,
        Cb: FnOnce(&mut V, T, &mut Context<V>) + 'static,
    {
        let (tx, rx) = async_channel::bounded(1);
        self.runtime.spawn(async move {
            let result = future.await;
            let _ = tx.send(result).await;
        });
        cx.spawn(async move |this, cx| {
            let Ok(result) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                on_complete(this, result, cx);
            });
        })
        .detach();
    }

    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        self.runtime.block_on(future)
    }
}
