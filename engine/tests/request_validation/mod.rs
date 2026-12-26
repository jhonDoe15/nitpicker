//! Small NestJS applications for the tests of `skipped-request-validation`.
#![allow(dead_code, reason = "each test target uses only some of these helpers")]
pub mod cases;
pub mod messages;

use std::path::PathBuf;
use std::process::Command;

pub const MAIN: (&str, &str) = (
    "src/main.ts",
    "import { NestFactory } from '@nestjs/core';
import { ValidationPipe } from '@nestjs/common';
async function bootstrap() {
  const app = await NestFactory.create(AppModule);
  app.useGlobalPipes(new ValidationPipe());
}
",
);
pub const LINE: (&str, &str) = (
    "src/line.ts",
    "import { IsInt } from 'class-validator';
export class Line {
  @IsInt()
  amount: number;
}
",
);

pub fn main_with(options: &str) -> String {
    MAIN.1
        .replace("new ValidationPipe()", &format!("new ValidationPipe({options})"))
}

pub fn controller(parameter: &str) -> String {
    format!(
        "import {{ Body, Controller, Post, UsePipes, ParseArrayPipe, Query }} from '@nestjs/common';
import {{ Order }} from './order';
import {{ Line }} from './line';
@Controller('orders')
export class OrdersController {{
  @Post()
  create({parameter}) {{}}
}}
"
    )
}

/// An order with one field, which holds lines.
pub fn order(field: &str) -> String {
    format!(
        "import {{ IsArray, IsString, IsOptional, ValidateNested }} from 'class-validator';
import {{ Type, Transform }} from 'class-transformer';
import {{ PartialType, PickType, OmitType }} from '@nestjs/swagger';
import {{ Checked }} from './checked';
import {{ Line }} from './line';
export class Order {{
  {field}
}}
"
    )
}

pub fn answered(case: &str, files: &[(&str, &str)]) -> serde_json::Value {
    let root: PathBuf = std::env::temp_dir().join(format!("np-request-rules-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let listed = files.iter().map(|(file, _)| *file);
    let names: Vec<&str> = listed.filter(|file| !file.contains("node_modules/")).collect();
    std::fs::write(root.join("files.txt"), names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["skipped-request-validation", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine");
    assert!(status.success());
    let text = std::fs::read_to_string(root.join("out.json")).expect("output");
    let _ = std::fs::remove_dir_all(&root);
    serde_json::from_str(&text).expect("json")
}

/// `file:line` and what the message says is missing.
pub fn reported(case: &str, files: &[(&str, &str)]) -> Vec<String> {
    let output = answered(case, files);
    assert_eq!(output["handBacks"], serde_json::json!([]));
    let kind = |message: &str| {
        let signs = [
            ("ParseArrayPipe", "list"),
            ("registers no pipe", "pipe"),
            ("without `@Type`", "type"),
            ("and `@Type(", "nested and type"),
            ("Add `@ValidateNested", "nested"),
        ];
        signs
            .iter()
            .find(|(sign, _)| message.contains(sign))
            .map_or("other", |(_, kind)| *kind)
            .to_string()
    };
    let text = |row: &serde_json::Value| {
        let message = kind(row["message"].as_str().expect("message"));
        format!("{}:{} {message}", row["file"].as_str().expect("file"), row["line"])
    };
    output["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(text)
        .collect()
}

/// What is reported for an order whose class body is `field`, bound with a plain `@Body()`.
pub fn field(case: &str, main: &str, field: &str) -> Vec<String> {
    let (controller, order) = (controller("@Body() order: Order"), order(field));
    reported(
        case,
        &[
            ("src/main.ts", main),
            LINE,
            ("src/orders.controller.ts", &controller),
            ("src/order.ts", &order),
        ],
    )
}

pub fn parameter(case: &str, text: &str) -> Vec<String> {
    let (controller, order) = (controller(text), order("@IsString() name: string;"));
    reported(
        case,
        &[
            MAIN,
            LINE,
            ("src/orders.controller.ts", &controller),
            ("src/order.ts", &order),
        ],
    )
}
