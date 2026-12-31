//! What `lost-update` reports (#6002). A case file holds `=== <why> [@<setup>]` before each case, whose first
//! file is `src/app.ts`, and `--- <file>` before each other file of it. `«` marks where a finding starts and is taken
//! out before the engine reads the code, so a case without one has to stay silent.
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

const COMMAND: &str = "lost-update";
const MARK: &str = "«";
const MAIN: &str = "src/app.ts";
/// The versions the claims about these libraries were checked with.
const MANIFEST: &str = r#"{ "name": "shop", "dependencies": {
  "@mikro-orm/core": "^7.2.0", "@prisma/client": "^6.19.0", "drizzle-orm": "^0.45.0", "knex": "^3.1.0",
  "kysely": "^0.28.0",
  "mongoose": "^9.13.0", "pg": "^8.13.0", "sequelize": "^6.37.0", "typeorm": "^1.1.0"
} }
"#;
const PRISMA_SCHEMA: &str = "datasource db {
  provider = \"postgresql\"
  url      = env(\"DATABASE_URL\")
}
";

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
            "import { eq } from 'drizzle-orm';
import { db } from './db';
import { usage, users } from './schema';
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
                    "import { boolean, integer, pgTable, serial, timestamp } from 'drizzle-orm/pg-core';
export const users = pgTable('users', { id: serial(), seen: boolean(), credits: integer(), updatedAt: timestamp() });
export const usage = pgTable('usage', { userId: integer().unique(), count: integer() });
",
                ),
            ],
        ),
        "typeorm" => (
            "import { Injectable } from '@nestjs/common';
import { InjectRepository } from '@nestjs/typeorm';
import { Repository } from 'typeorm';
import { dataSource } from './data-source';
import { Flight, Wallet } from './entities';
const flights = dataSource.getRepository(Flight);
const wallets = dataSource.getRepository(Wallet);
",
            &[
                (
                    "src/data-source.ts",
                    "import { DataSource } from 'typeorm';
export const dataSource = new DataSource({
  type: 'postgres',
  url: process.env.DATABASE_URL,
  entities: ['src/*.ts'],
});
",
                ),
                (
                    "src/entities.ts",
                    "import { Column, Entity, PrimaryColumn, VersionColumn } from 'typeorm';
@Entity() export class Wallet { @PrimaryColumn() id: string; @Column() userId: string; @Column() balance: number; }
@Entity() export class Flight { @PrimaryColumn() id: string; @Column() seats: number;
  @VersionColumn() version: number; }
",
                ),
            ],
        ),
        "sequelize" => (
            "import { Product, sequelize, Shop, Ticket } from './models';\n",
            &[(
                "src/models.js",
                "import { DataTypes, Model, Sequelize } from 'sequelize';
export const sequelize = new Sequelize(process.env.DATABASE_URL, { dialect: 'postgres' });
export const Shop = sequelize.define('Shop', { sales: DataTypes.INTEGER });
export const Ticket = sequelize.define('Ticket', { left: DataTypes.INTEGER }, { version: true });
export class Product extends Model {}
Product.init({ stock: DataTypes.INTEGER, shopId: DataTypes.INTEGER }, { sequelize });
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
            "import { db } from './db';\n",
            &[(
                "src/db.ts",
                "import { Kysely, PostgresDialect } from 'kysely';
import { Pool } from 'pg';
export const db = new Kysely<any>({ dialect: new PostgresDialect({ pool: new Pool() }) });
",
            )],
        ),
        "mikro" => (
            "import { EntityManager, MikroORM } from '@mikro-orm/postgresql';
import { Account } from './entities';
const orm = await MikroORM.init({ clientUrl: process.env.DATABASE_URL, entities: ['src/*.ts'] });
",
            &[(
                "src/entities.ts",
                "import { Entity, PrimaryKey, Property } from '@mikro-orm/core';
@Entity() export class Account { @PrimaryKey() id: number; @Property() balance: number; }
",
            )],
        ),
        "mongoose" => (
            "import mongoose from 'mongoose';\nimport { Article, Cart, Payment, Product, User } from './models';\n",
            &[(
                "src/models.js",
                "import mongoose from 'mongoose';
const { model, Schema } = mongoose;
export const Article = model('Article', new Schema({ slug: String, views: Number }));
const product = { type: 'ObjectId', ref: 'Product' };
export const Cart = model('Cart', new Schema({ total: Number, items: [{ product, quantity: Number }] }));
export const Payment = model('Payment', new Schema({ amount: Number }));
export const Product = model('Product', new Schema({ stock: Number }));
const wallet = { balance: Number, history: [{ amount: Number }] };
export const User = model('User', new Schema({ balance: Number, usage: Number, wallet }));
",
            )],
        ),
        "supabase" => (
            "import { supabase } from './supabase';\n",
            &[(
                "src/supabase.ts",
                "import { createClient } from '@supabase/supabase-js';
export const supabase = createClient(process.env.SUPABASE_URL!, process.env.SUPABASE_KEY!);
",
            )],
        ),
        "pg" => ("import { Pool } from 'pg';\nconst pool = new Pool();\n", &[]),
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
            add(&mut files, "package.json", MANIFEST);
            if from == "prisma" || from == "nest" {
                add(&mut files, "prisma/schema.prisma", PRISMA_SCHEMA);
            }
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
    let root: PathBuf = std::env::temp_dir().join(format!("np-lost-update-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let is_source = |file: &&str| [".ts", ".tsx", ".js"].iter().any(|end| file.ends_with(end));
    let names: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).filter(is_source).collect();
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
            assert_cases(include_str!(concat!("lost_update/", $file, ".txt")));
        })*
    };
}

case_files! {
    prisma_numbers_written_back_are_reported "reported/prisma"
    query_builder_and_sql_numbers_written_back_are_reported "reported/builders"
    entity_numbers_changed_and_saved_are_reported "reported/entities"
    document_numbers_written_back_are_reported "reported/documents"
    the_number_is_followed_through_values_and_sums "reported/values"
    the_number_is_followed_through_functions_of_the_project "reported/helpers"
    the_isolation_that_helps_depends_on_the_database "protection/isolation"
    a_lock_held_from_the_read_to_the_write_is_silent "protection/locks"
    protection_that_does_not_hold_changes_nothing "protection/weak"
    a_version_counts_only_where_the_library_compares_it "protection/versions"
    a_condition_that_notices_the_other_request_is_silent "protection/conditions"
    sums_of_the_database_are_silent "silent/database_sums"
    numbers_that_must_not_be_added_twice_are_silent "silent/other_numbers"
    numbers_for_another_row_are_silent "silent/other_rows"
    state_that_no_database_shares_is_silent "silent/no_shared_database"
    code_that_runs_alone_is_silent "silent/one_writer"
    code_that_does_not_show_enough_is_silent "silent/not_shown"
    a_wallet_service_mixes_right_and_wrong_methods "realistic/wallet"
    a_shop_mixes_right_and_wrong_routes "realistic/shop"
    a_paid_app_mixes_right_and_wrong_actions "realistic/credits"
    shapes_that_public_projects_showed_to_be_safe "from_public_code/silent"
    locks_and_versions_that_reviewers_wrote_another_way_are_silent "from_review/locks"
    reads_and_values_that_reviewers_wrote_another_way_are_silent "from_review/reads"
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
fn the_message_names_the_number_the_harm_and_the_fix_of_the_library() {
    let expected: Vec<&str> = include_str!("lost_update/messages/expected.txt").lines().collect();
    assert_eq!(messages(include_str!("lost_update/messages/code.txt")), expected);
}
