//! What `query-outside-transaction` reports. A case file holds `=== <why> [@<setup>]` before each case, whose first
//! file is `src/app.ts`, and `--- <file>` before each other file of it. `«` marks where a finding starts and is taken
//! out before the engine reads the code, so a case without one has to stay silent.
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

const COMMAND: &str = "query-outside-transaction";
const MARK: &str = "«";
const MAIN: &str = "src/app.ts";

type Files = Vec<(String, String)>;

/// The imports that stand before `src/app.ts`, and the other files of a setup.
fn setup(name: &str) -> (&'static str, &'static [(&'static str, &'static str)]) {
    match name {
        "" => ("", &[]),
        "prisma" => (
            "import { prisma } from './db';\n",
            &[(
                "src/db.ts",
                "import { PrismaClient } from '@prisma/client';\nexport const prisma = new PrismaClient();\n",
            )],
        ),
        "nest" => (
            "import { Inject, Injectable } from '@nestjs/common';\nimport { PrismaService } from './prisma.service';\n",
            &[(
                "src/prisma.service.ts",
                "import { Injectable, OnModuleInit } from '@nestjs/common';
import { PrismaClient } from '@prisma/client';
@Injectable()
export class PrismaService extends PrismaClient implements OnModuleInit {
  async onModuleInit() { await this.$connect(); }
}
",
            )],
        ),
        "drizzle" => (
            "import { eq, exists, inArray, sql } from 'drizzle-orm';
import { db } from './db';
import { orders, users } from './schema';
",
            &[
                (
                    "src/db.ts",
                    "import { drizzle } from 'drizzle-orm/node-postgres';
import { Pool } from 'pg';
import * as schema from './schema';
export const db = drizzle(new Pool({ connectionString: process.env.DATABASE_URL }), { schema });
",
                ),
                (
                    "src/schema.ts",
                    "import { boolean, integer, pgTable, serial } from 'drizzle-orm/pg-core';
export const users = pgTable('users', { id: serial(), seen: boolean(), misses: integer(), orders: integer() });
export const orders = pgTable('orders', { id: serial(), userId: integer(), parent: integer(), position: integer() });
export const auditLogs = pgTable('audit_logs', { id: serial() });
",
                ),
            ],
        ),
        "typeorm" => (
            "import { Injectable } from '@nestjs/common';
import { InjectDataSource, InjectEntityManager, InjectRepository } from '@nestjs/typeorm';
import { BaseEntity, DataSource, EntityManager, Repository } from 'typeorm';
import { Order, User } from './entities';
",
            &[(
                "src/entities.ts",
                "import { Entity, PrimaryColumn } from 'typeorm';
@Entity() export class User { @PrimaryColumn() id: string; }
@Entity() export class Order { @PrimaryColumn() id: string; userId: string; }
",
            )],
        ),
        "sequelize" => (
            "import { Order, sequelize, Stock } from './models';\n",
            &[(
                "src/models.js",
                "import { DataTypes, Model, Sequelize } from 'sequelize';
export const sequelize = new Sequelize(process.env.DATABASE_URL);
export const Order = sequelize.define('Order', { open: DataTypes.BOOLEAN });
export class Stock extends Model {}
Stock.init({ count: DataTypes.INTEGER }, { sequelize });
export const AuditLog = sequelize.define('AuditLog', {});
",
            )],
        ),
        "knex" => (
            "import { knex } from './db';\n",
            &[(
                "src/db.ts",
                "import createKnex from 'knex';
export const knex = createKnex({ client: 'pg', connection: process.env.DATABASE_URL });
",
            )],
        ),
        "kysely" => (
            "import { sql } from 'kysely';\nimport { db } from './db';\n",
            &[(
                "src/db.ts",
                "import { Kysely, PostgresDialect } from 'kysely';
import { Pool } from 'pg';
export const db = new Kysely<any>({ dialect: new PostgresDialect({ pool: new Pool() }) });
",
            )],
        ),
        "mikro" => (
            "import { EntityManager, EntityRepository } from '@mikro-orm/postgresql';
import { Attempt, Order } from './entities';
",
            &[(
                "src/entities.ts",
                "import { Entity, PrimaryKey } from '@mikro-orm/core';
@Entity() export class Order { @PrimaryKey() id: number; }
@Entity() export class Attempt { @PrimaryKey() id: number; }
",
            )],
        ),
        other => panic!("no setup {other}"),
    }
}

fn add(files: &mut Files, name: &str, text: &str) {
    files.retain(|(known, _)| known != name);
    files.push((name.to_string(), text.to_string()));
}

fn cases(text: &str) -> Vec<(&str, Files)> {
    let mut cases: Vec<(&str, Files)> = Vec::new();
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("=== ") {
            let (name, from) = title.split_once(" @").unwrap_or((title, ""));
            let (head, others) = setup(from);
            let mut files = Files::new();
            add(&mut files, "package.json", "{ \"name\": \"shop\" }\n");
            others.iter().for_each(|(file, text)| add(&mut files, file, text));
            add(&mut files, MAIN, head);
            cases.push((name, files));
        } else if let Some(file) = line.strip_prefix("--- ") {
            add(&mut cases.last_mut().expect("case").1, file, "");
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
    let root: PathBuf = std::env::temp_dir().join(format!("np-outside-transaction-{}-{case}", std::process::id()));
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

/// Every case that differs, so that one run shows all that is left to do.
fn assert_cases(text: &str) {
    let mut wrong: BTreeMap<&str, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for (name, files) in cases(text) {
        let (expected, files) = unmarked(&files);
        let mut found: Vec<String> = findings(name, &files).iter().map(place).collect();
        found.sort();
        if found != expected {
            wrong.insert(name, (expected, found));
        }
    }
    let told = |(name, (expected, found)): (&&str, &(Vec<String>, Vec<String>))| {
        format!(
            "{name}\n  expected {}\n  found    {}\n",
            expected.join(" "),
            found.join(" ")
        )
    };
    assert!(
        wrong.is_empty(),
        "{} cases differ:\n{}",
        wrong.len(),
        wrong.iter().map(told).collect::<String>()
    );
}

macro_rules! case_files {
    ($($test:ident $file:literal)*) => {
        $(#[test]
        fn $test() {
            assert_cases(include_str!(concat!("query_outside_transaction/", $file)));
        })*
    };
}

case_files! {
    prisma_queries_on_the_outer_client_are_reported "reported/prisma.txt"
    drizzle_queries_on_the_outer_client_are_reported "reported/drizzle.txt"
    typeorm_queries_on_the_outer_client_are_reported "reported/typeorm.txt"
    sequelize_queries_without_the_transaction_are_reported "reported/sequelize.txt"
    knex_kysely_mikro_orm_and_query_runner_queries_are_reported "reported/builders.txt"
    calls_of_functions_that_use_the_outer_client_are_reported "reported/helpers.txt"
    queries_on_the_transaction_are_silent "silent/on_the_transaction.txt"
    code_that_sends_no_query_in_the_transaction_is_silent "silent/no_query_yet.txt"
    writes_that_have_to_survive_a_rollback_are_silent "silent/on_purpose.txt"
    clients_that_share_the_connection_of_the_transaction_are_silent "silent/same_connection.txt"
    code_that_does_not_show_enough_is_silent "silent/not_sure.txt"
    a_shop_mixes_right_and_wrong_queries "realistic/shop.txt"
    a_workspace_api_mixes_right_and_wrong_queries "realistic/workspace.txt"
    a_booking_service_mixes_right_and_wrong_queries "realistic/booking.txt"
    queries_that_reviews_found_are_reported "reviewed/reported.txt"
    shapes_that_reviews_found_stay_silent "reviewed/silent.txt"
}

/// The messages of the cases of a text file, in the order of the code.
fn messages(text: &str) -> Vec<String> {
    let mut told = Vec::new();
    for (name, files) in cases(text) {
        let mut rows = findings(name, &unmarked(&files).1);
        rows.sort_by_key(|row| (row["line"].as_u64(), row["column"].as_u64()));
        told.extend(
            rows.iter()
                .map(|row| row["message"].as_str().expect("message").to_string()),
        );
    }
    told
}

#[test]
fn the_message_names_the_query_the_harm_and_the_fix() {
    let expected: Vec<&str> = include_str!("query_outside_transaction/messages/expected.txt")
        .lines()
        .collect();
    assert_eq!(
        messages(include_str!("query_outside_transaction/messages/code.txt")),
        expected
    );
}

#[test]
fn long_chains_of_values_and_calls_finish_quickly() {
    let mut code = String::from("=== chains @prisma\nlet a0: any = prisma;\n");
    for index in 1..40 {
        let before = index - 1;
        code.push_str(&format!("const a{index} = a{before} ?? a{before};\n"));
    }
    for index in 0..200 {
        let next = index + 1;
        code.push_str(&format!(
            "const f{index} = async () => {{ await f{next}(); await f{next}(); }};\n"
        ));
    }
    code.push_str("const f200 = async () => a39.stock.deleteMany();\n");
    code.push_str(
        "export const run = () => prisma.$transaction(async (tx) => { await f0(); await a39.note.count(); });\n",
    );
    let started = std::time::Instant::now();
    for (name, files) in cases(&code) {
        findings(name, &files);
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}
