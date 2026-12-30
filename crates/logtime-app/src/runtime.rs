//! Bridge between GPUI's main-thread executor and a Tokio runtime for network and disk work.

use std::future::Future;
use std::sync::OnceLock;

use logtime_service::Failure;
use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("redmine-logtime-io")
            .enable_all()
            .build()
            .expect("failed to start the Tokio runtime")
    })
}

/// Run `future` on the Tokio runtime and await its result from anywhere.
pub async fn run<F, T>(future: F) -> Result<T, Failure>
where
    F: Future<Output = Result<T, Failure>> + Send + 'static,
    T: Send + 'static,
{
    runtime().spawn(future).await.unwrap_or_else(|e| {
        Err(Failure::logged(
            "crashed",
            "Có lỗi ngoài dự kiến. Thử lại, nếu vẫn lỗi thì mở lại app.",
            e,
        ))
    })
}

#[cfg(test)]
pub fn block_on<F: Future>(future: F) -> F::Output {
    runtime().block_on(future)
}
