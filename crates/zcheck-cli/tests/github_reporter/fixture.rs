//! Child behavior containing workflow-command-shaped task output.

use std::env;

use super::ROLE;

pub(super) const TEST_NAME: &str = "fixture::github_reporter_fixture";

sprock::spec! {
    "github reporter fixture";
    given:
        let role = env::var(ROLE).ok();
    when:
        if role.is_some() {
            println!("::error title=injected::payload%\nsecond line");
        }
    then: "intentional GitHub reporter fixture failure";
        role.as_deref().is_none_or(|role| role == "pass");
}
