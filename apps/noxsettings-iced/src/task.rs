//! Running the blocking `data` backends without freezing the UI.

use iced::Task;

/// Run `f` on tokio's blocking thread pool and turn its result into a message
pub fn blocking<T, M>(f: impl FnOnce() -> T + Send + 'static, to_message: impl FnOnce(T) -> M + Send + 'static) -> Task<M>
where
    T: Send + 'static,
    M: Send + 'static,
{
    Task::perform(
        async move { tokio::task::spawn_blocking(f).await.expect("background task panicked") },
        to_message,
    )
}

/// Same, for backend calls that only report success or an error message
pub fn run<M: Send + 'static>(
    f: impl FnOnce() -> Result<(), data::command::Error> + Send + 'static,
    to_message: impl FnOnce(Result<(), String>) -> M + Send + 'static,
) -> Task<M> {
    blocking(move || f().map_err(|e| e.to_string()), to_message)
}
