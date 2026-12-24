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
                    "import { boolean, integer, pgTable, serial } from 'drizzle-orm/pg-core';
export const users = pgTable('users', { id: serial(), seen: boolean(), credits: integer() });
export const usage = pgTable('usage', { userId: integer().unique(), count: integer() });
",
                ),
            ],
        ),
        "typeorm" => (
            "import { Injectable } from '@nestjs/common';
import { InjectRepository } from '@nestjs/typeorm';
import { DataSource, Repository } from 'typeorm';
import { Flight, Wallet } from './entities';
",
            &[(
                "src/entities.ts",
                "import { Column, Entity, PrimaryColumn, VersionColumn } from 'typeorm';
@Entity() export class Wallet { @PrimaryColumn() id: string; @Column() userId: string; @Column() balance: number; }
@Entity() export class Flight { @PrimaryColumn() id: string; @Column() seats: number;
  @VersionColumn() version: number; }
",
            )],
        ),
        "sequelize" => (
            "import { Product, sequelize, Shop, Ticket } from './models';\n",
            &[(
                "src/models.js",
                "import { DataTypes, Model, Sequelize } from 'sequelize';
export const sequelize = new Sequelize(process.env.DATABASE_URL);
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
            "import { EntityManager } from '@mikro-orm/postgresql';
import { Account } from './entities';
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
export const Cart = model('Cart', new Schema({ items: [{ product, quantity: Number }] }));
export const Payment = model('Payment', new Schema({ amount: Number }));
export const Product = model('Product', new Schema({ stock: Number }));
export const User = model('User', new Schema({ balance: Number, usage: Number, wallet: { balance: Number } }));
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
    (places, files.iter().map(|(file, text)| (file.clone(), text.replace(MARK, ""))).collect())
}

fn findings(case: &str, files: &Files) -> Vec<Value> {
    let root: PathBuf = std::env::temp_dir().join(format!("np-lost-update-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).filter(|file| !file.ends_with("json")).collect();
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
    format!("{}:{}:{}", row["file"].as_str().expect("file"), row["line"], row["column"])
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
        format!("{name}\n  expected {}\n  found    {}\n", expected.join(" "), found.join(" "))
    };
    assert!(wrong.is_empty(), "{} cases differ:\n{}", wrong.len(), wrong.iter().map(told).collect::<String>());
}

macro_rules! case_files {
    ($($test:ident $file:literal)*) => {
        $(#[test]
        fn $test() {
            assert_cases(include_str!(concat!("lost_update/reported/", $file)));
        })*
    };
}

case_files! {
    prisma_numbers_written_back_are_reported "prisma.txt"
    query_builder_and_sql_numbers_written_back_are_reported "builders.txt"
    entity_numbers_changed_and_saved_are_reported "entities.txt"
    document_numbers_written_back_are_reported "documents.txt"
}
