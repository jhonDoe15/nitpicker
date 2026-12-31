use super::consumers::Library;
use super::judge::{Found, Hidden};
use crate::cli::typescript::shown;
use std::path::Path;

struct Said {
    effect: String,
    caught: &'static str,
    thrown: &'static str,
}

fn job(name: &str, caught: &'static str) -> Said {
    Said {
        effect: format!(
            "so {name} marks the job as completed: it is not tried again and never shows up as failed"
        ),
        caught,
        thrown: "",
    }
}

fn message(effect: &str, caught: &'static str) -> Said {
    Said {
        effect: effect.to_string(),
        caught,
        thrown: "",
    }
}

fn said(library: Library) -> Said {
    const RABBIT: &str = "so the message is acknowledged and RabbitMQ deletes it";
    const AGAIN: &str = "Throw the error again.";
    match library {
        Library::BullMq => job(
            "BullMQ",
            "Throw the error again, or an `UnrecoverableError` when the job must not run twice.",
        ),
        Library::Bull => job(
            "Bull",
            "Throw the error again, after `job.discard()` when the job must not run twice.",
        ),
        Library::PgBoss => job(
            "pg-boss",
            "Throw the error again, with `retryLimit: 0` on the queue when the job must not run twice.",
        ),
        Library::PgBossBatch => job(
            "pg-boss",
            "Call `boss.fail` with the id of this job, because an error thrown here fails the whole batch.",
        ),
        Library::BeeQueue => job("Bee-Queue", AGAIN),
        Library::Agenda => job("Agenda", AGAIN),
        Library::Kafka => Said {
            thrown: ", and send the message to a dead-letter topic here",
            ..message(
                "so Kafka moves on and the message is lost",
                "Send the message to a dead-letter topic here. Throw only when a later try can succeed, because \
                 KafkaJS repeats the message or stops the consumer until it does.",
            )
        },
        Library::Amqp => message(
            RABBIT,
            "Call `nack(message, false, false)` in place of `ack`, which hands it to the dead-letter exchange of the \
             queue. Without one it is still lost.",
        ),
        Library::RabbitSubscribe => message(
            RABBIT,
            "Return `new Nack()` instead, which hands it to the dead-letter exchange of the queue. Without one it is \
             still lost.",
        ),
        Library::Lambda => message(
            "so Lambda deletes the message from the queue",
            "Return its `messageId` in `batchItemFailures`, and turn on `ReportBatchItemFailures` for the trigger.",
        ),
        Library::SqsConsumer => message("so sqs-consumer deletes the message from the queue", AGAIN),
        Library::PubSub => message("so Pub/Sub deletes the message", "Call `message.nack()` in place of `ack`."),
        Library::Cloudflare => message(
            "so Cloudflare deletes the message from the queue",
            "Call `message.retry()` here.",
        ),
    }
}

pub fn of(project: &Path, found: &Found) -> String {
    let Said {
        effect,
        caught,
        thrown,
    } = said(found.library);
    match &found.hidden {
        Hidden::Here(how) => format!("This catch {how}, {effect}. {caught}"),
        Hidden::Helper {
            name,
            file,
            answers,
        } => {
            let checked = if *answers {
                ", or check here what it returns and throw then"
            } else {
                ""
            };
            format!(
                "`{name}` ({}) catches its own failure, {effect}. Let it throw{thrown}{checked}.",
                shown(file, project)
            )
        }
    }
}
