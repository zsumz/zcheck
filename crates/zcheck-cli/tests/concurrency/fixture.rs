//! Child-process behaviors for scheduler integration tests.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use super::{DELAY, EVENTS, MARKER, ROLE, TASK};

pub(super) const TEST_NAME: &str = "fixture::concurrency_fixture";

sprock::spec! {
    "concurrency fixture";
    given:
        let role = env::var(ROLE).ok();
    when:
        if role.is_some() {
            let task = env::var(TASK).unwrap_or_default();
            event("start", &task);
            if let Some(marker) = env::var_os(MARKER) {
                assert!(fs::write(marker, &task).is_ok());
            }
            let delay = env::var(DELAY)
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or_default();
            thread::sleep(Duration::from_millis(delay));
            event("end", &task);
        }
    then: "intentional scheduler fixture failure";
        role.as_deref().is_none_or(|role| role == "work");
}

fn event(kind: &str, task: &str) {
    let Some(path) = env::var_os(EVENTS).map(PathBuf::from) else {
        return;
    };
    let file = OpenOptions::new().create(true).append(true).open(path);
    assert!(file.is_ok());
    let Some(mut file) = file.ok() else {
        return;
    };
    assert!(
        file.write_all(format!("{kind}:{task}\n").as_bytes())
            .is_ok()
    );
    assert!(file.flush().is_ok());
}
