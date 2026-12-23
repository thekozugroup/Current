//! The free-standing `dispatch` with the folder from `CURRENT_DATA_DIR`. In a file of
//! its own because it changes the environment of the whole process.
#![allow(missing_docs, unsafe_code, clippy::unwrap_used)]

use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

/// The smallest possible executor, to show that no runtime is needed.
fn block_on<T>(future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn dispatch_works_from_any_thread_without_a_runtime() {
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("file");
    std::fs::write(&blocked, "not a folder").unwrap();
    // SAFETY: the only test in this process, before any other thread exists.
    unsafe { std::env::set_var("CURRENT_DATA_DIR", &blocked) };
    let error = block_on(current_core::dispatch("spaces/list", "{}")).unwrap_err();
    assert_eq!(error.code, current_core::ErrorCode::Storage);

    // Works once the folder is fine, without a restart.
    // SAFETY: as above. The crate's worker threads do not read the environment here.
    unsafe { std::env::set_var("CURRENT_DATA_DIR", dir.path().join("data")) };
    let threads: Vec<_> = (0..8)
        .map(|i| {
            std::thread::spawn(move || {
                let body = format!("{{\"name\": \"Space {i}\"}}");
                block_on(current_core::dispatch("spaces/create", &body)).unwrap();
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    let list = block_on(current_core::dispatch("spaces/list", "")).unwrap();
    assert_eq!(list.matches("\"name\"").count(), 8);
}
