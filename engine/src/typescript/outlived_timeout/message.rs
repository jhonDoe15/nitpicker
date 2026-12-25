//! What a finding says: what goes wrong after the timeout, and how to end the work with it.
use super::harm::{Found, Harm};

fn name(harm: Harm) -> &'static str {
    match harm {
        Harm::ConnectionTaken | Harm::LockTaken => "taken-away",
        Harm::DoneTwice { .. } => "done-twice",
        Harm::WritesLater => "writes-later",
        Harm::PoolConnectionLost { .. } | Harm::LockLost | Harm::ClientLost => "never-given-back",
        Harm::GoesOnPaying { .. } => "goes-on-paying",
    }
}

fn connection(names: &str) -> String {
    let instead = match names {
        "" => "Wait until the work has ended before you roll back or give the connection back, or end the work with a \
               signal."
            .to_string(),
        advice => format!("Destroy the connection after a timeout with `{advice}`, or wait until the work has ended."),
    };
    format!(
        "goes on after the timeout, while its connection goes back to the pool or its transaction ends. Its next \
         statements then run inside the work of another request, or outside of any transaction. {instead}"
    )
}

fn twice(called: &str, subject: &str, has_fresh_key: bool) -> String {
    let what = if called == subject { "It".to_string() } else { format!("`{called}`") };
    let advice = match has_fresh_key {
        true => "The idempotency key is new for each try, so it protects nothing: make it once, before the first try.",
        false => "Give each try the same idempotency key, or look for the result of the first try before the next one.",
    };
    format!(
        "is not stopped by the timeout, and the code then does the same again while the first try may still succeed. \
         {what} can take effect twice. {advice}"
    )
}

/// The harm, the work and the message of a finding.
pub fn of(found: &Found, subject: &str) -> (&'static str, String) {
    let said = match found.harm {
        Harm::ConnectionTaken => connection(&found.names),
        Harm::LockTaken => {
            "goes on after the timeout, but the lock is free by then, so that the next holder changes the \
             same data at the same time. Keep the lock until the work has ended, or end the work with a signal."
                .to_string()
        }
        Harm::DoneTwice { has_fresh_key } => twice(&found.names, subject, has_fresh_key),
        Harm::WritesLater => format!(
            "goes on after the timeout and still runs `{}`, although the caller has been told that it failed. Pass it \
             an AbortSignal that the timeout aborts and check the signal before each write, or tell the caller that \
             the work is still running.",
            found.names
        ),
        Harm::PoolConnectionLost { is_mysql } => {
            let advice = match is_mysql {
                true => {
                    "Release the late connection when it arrives, with `.then((connection) => connection.release())`."
                }
                false => {
                    "Set `connectionTimeoutMillis` of the pool below this time, or release the late connection when it \
                     arrives."
                }
            };
            format!(
                "still takes a connection after the timeout, and nobody gives it back: each timeout leaves the pool \
                 with one connection less. {advice}"
            )
        }
        Harm::LockLost => {
            "still takes the lock after the timeout, and nobody gives it back: everything that needs the \
             lock then waits forever. Use `withTimeout` of the lock's own package, or release the lock when it arrives."
                .to_string()
        }
        Harm::ClientLost => {
            "goes on connecting after the timeout, and nobody can close the client any more. Close the \
             client when the time is over."
                .to_string()
        }
        Harm::GoesOnPaying { option } => format!(
            "goes on asking the model after the timeout, and each answer is paid for though nobody reads it. Pass a \
             signal that ends with the timeout as `{option}`{}, such as `AbortSignal.timeout(ms)`.",
            if found.names == subject { String::new() } else { format!(" to `{}`", found.names) }
        ),
    };
    (name(found.harm), format!("`{subject}` {said}"))
}
