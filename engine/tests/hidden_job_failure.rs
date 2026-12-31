//! What `hidden-job-failure` reports. A case file holds `=== <why> [@<setup>]` before each case, whose first file is
//! `src/app.ts`, and `--- <file>` before each other file of it. `«` marks where a finding starts and is taken out
//! before the engine reads the code, so a case without one has to stay silent.
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

const COMMAND: &str = "hidden-job-failure";
const MARK: &str = "«";
const MAIN: &str = "src/app.ts";
const SERVICES: &str = "import { PrismaClient } from '@prisma/client';
import { createClient } from 'redis';
import { createTransport } from 'nodemailer';
import { createCdn } from '@acme/cdn';
import pino from 'pino';
export const cdn = createCdn(process.env.CDN_URL);
export const connection = { url: process.env.REDIS_URL };
export const db = new PrismaClient();
export const logger = pino();
export const mailer = createTransport(process.env.SMTP_URL);
export const redis = createClient();
";
const MAIL_SERVICE: &str = "import { Injectable } from '@nestjs/common';
import { createTransport } from 'nodemailer';
@Injectable()
export class MailService {
  private readonly transport = createTransport(process.env.SMTP_URL);
  async send(to: string, template: string) {
    await this.transport.sendMail({ to, subject: template });
  }
}
";

type Files = Vec<(String, String)>;

/// The imports that stand before `src/app.ts`.
fn head(setup: &str) -> &'static str {
    match setup {
        "" => "",
        "bullmq" => {
            "import { Worker } from 'bullmq';
import { cdn, connection, db, logger, mailer, redis } from './services';
"
        }
        "nest-bullmq" => {
            "import { OnWorkerEvent, Processor, WorkerHost } from '@nestjs/bullmq';
import { Logger } from '@nestjs/common';
import { Job } from 'bullmq';
import { MailService } from './mail.service';
"
        }
        "nest-bull" => {
            "import { Process, Processor } from '@nestjs/bull';
import { Logger } from '@nestjs/common';
import { Job } from 'bull';
import { MailService } from './mail.service';
"
        }
        other => panic!("no setup {other}"),
    }
}

fn cases(text: &str) -> Vec<(&str, Files)> {
    let mut cases: Vec<(&str, Files)> = Vec::new();
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("=== ") {
            let (name, setup) = title.split_once(" @").unwrap_or((title, ""));
            let given = [
                ("package.json", "{ \"name\": \"shop\" }\n"),
                ("src/services.ts", SERVICES),
                ("src/mail.service.ts", MAIL_SERVICE),
                (MAIN, head(setup)),
            ];
            cases.push((
                name,
                given.map(|(file, text)| (file.to_string(), text.to_string())).to_vec(),
            ));
        } else if let Some(file) = line.strip_prefix("--- ") {
            cases
                .last_mut()
                .expect("case")
                .1
                .push((file.to_string(), String::new()));
        } else {
            let text = &mut cases.last_mut().expect("case").1.last_mut().expect("file").1;
            text.push_str(line);
            text.push('\n');
        }
    }
    cases
}

/// The `file:line:column` of each mark, and the files without them.
fn unmarked(files: &Files) -> (Vec<String>, Files) {
    let mut places = Vec::new();
    for (file, text) in files {
        for (index, line) in text.lines().enumerate() {
            for (mark, (at, _)) in line.match_indices(MARK).enumerate() {
                let column = line[..at].encode_utf16().count() - mark + 1;
                places.push(format!("{file}:{}:{column}", index + 1));
            }
        }
    }
    places.sort();
    (
        places,
        files
            .iter()
            .map(|(file, text)| (file.clone(), text.replace(MARK, "")))
            .collect(),
    )
}

fn findings(case: &str, files: &Files) -> Vec<Value> {
    let root: PathBuf = std::env::temp_dir().join(format!("np-hidden-job-failure-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let names: Vec<&str> = files
        .iter()
        .map(|(file, _)| file.as_str())
        .filter(|file| !file.ends_with("json"))
        .collect();
    std::fs::write(root.join("files.txt"), names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([COMMAND, "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine runs");
    assert!(status.success(), "{case}");
    let output = std::fs::read_to_string(root.join("out.json")).expect("output");
    let _ = std::fs::remove_dir_all(&root);
    let output: Value = serde_json::from_str(&output).expect("json");
    assert_eq!(output["handBacks"], serde_json::json!([]), "{case}");
    output["findings"].as_array().expect("findings").clone()
}

fn place(row: &Value) -> String {
    format!(
        "{}:{}:{}",
        row["file"].as_str().expect("file"),
        row["line"],
        row["column"]
    )
}

/// Lists every case that differs, so that one run shows all that is left to do.
fn assert_cases(text: &str) {
    let mut wrong = Vec::new();
    for (name, files) in cases(text) {
        let (expected, files) = unmarked(&files);
        let mut found: Vec<String> = findings(name, &files).iter().map(place).collect();
        found.sort();
        if found != expected {
            wrong.push(format!(
                "{name}\n  expected {}\n  found    {}\n",
                expected.join(" "),
                found.join(" ")
            ));
        }
    }
    assert!(wrong.is_empty(), "{} cases differ:\n{}", wrong.len(), wrong.concat());
}

macro_rules! case_files {
    ($($test:ident $file:literal)*) => {
        $(#[test]
        fn $test() {
            assert_cases(include_str!(concat!("hidden_job_failure/", $file)));
        })*
    };
}

case_files! {
    jobs_of_bull_and_similar_queues_are_reported "reported/bull.txt"
    messages_of_brokers_are_reported "reported/brokers.txt"
    functions_that_hide_the_failure_from_the_job_are_reported "reported/helpers.txt"
    failures_that_are_easy_to_miss_are_reported "reported/edges.txt"
    a_failure_that_reaches_the_queue_is_silent "silent/reaches_the_queue.txt"
    a_failure_that_is_recorded_elsewhere_is_silent "silent/recorded_elsewhere.txt"
    a_failure_beside_the_work_of_the_job_is_silent "silent/not_the_work.txt"
    code_that_does_not_show_enough_is_silent "silent/not_sure.txt"
    failures_that_are_handled_in_less_common_ways_are_silent "silent/edges.txt"
    a_shop_mixes_right_and_wrong_jobs "realistic/shop.txt"
    a_search_service_mixes_right_and_wrong_consumers "realistic/events.txt"
}

/// `<what the finding is known by> | <message>` of each finding, in the order of the code.
fn told(text: &str) -> Vec<String> {
    let mut told = Vec::new();
    for (name, files) in cases(text) {
        let mut rows = findings(name, &unmarked(&files).1);
        rows.sort_by_key(|row| (row["line"].as_u64(), row["column"].as_u64()));
        told.extend(rows.iter().map(|row| {
            let subject = row["data"]["subject"].as_str().expect("subject");
            format!("{subject} | {}", row["message"].as_str().expect("message"))
        }));
    }
    told
}

#[test]
fn the_message_names_what_the_queue_does_and_the_fix() {
    let expected: Vec<&str> = include_str!("hidden_job_failure/messages/expected.txt")
        .lines()
        .collect();
    assert_eq!(told(include_str!("hidden_job_failure/messages/code.txt")), expected);
}
