//! Applications in which the rules do run, or may run, in a way that is easy to overlook.
mod request_validation;

use request_validation::{LINE, MAIN, answered, controller, field, main_with, order, reported};

const LINES: &str = "@IsArray() lines: Line[];";
const RULED: &str = "import { IsArray, IsInt, IsString, ValidateNested } from 'class-validator';
import { Type } from 'class-transformer';
import { PartialType, PickType, OmitType } from '@nestjs/swagger';
import { Line } from './line';
";
const BASE: &str = "export class Base {
  @ValidateNested({ each: true }) @Type(() => Line) lines: Line[];
  @IsInt() total: number;
}
";
const START: &str = "import { NestFactory } from '@nestjs/core';
async function bootstrap() {
  const app = await NestFactory.create(AppModule);
  await app.listen(3000);
}
";

/// What is reported for an application with a pipe, whose order is written as `order`, with `extra` files.
fn with_order(case: &str, order: &str, extra: &[(&str, &str)]) -> Vec<String> {
    let controller = controller("@Body() order: Order");
    let mut files = vec![
        MAIN,
        ("src/orders.controller.ts", controller.as_str()),
        ("src/order.ts", order),
    ];
    if !extra.iter().any(|(file, _)| *file == LINE.0) {
        files.push(LINE);
    }
    files.extend(extra);
    reported(case, &files)
}

/// What is reported for an application that names no pipe, but for what the files say.
fn without_pipe(case: &str, files: &[(&str, &str)]) -> Vec<String> {
    let controller = controller("@Body() line: Line").replace("UsePipes, ParseArrayPipe, ", "");
    let mut all = vec![LINE, ("src/orders.controller.ts", controller.as_str())];
    all.extend(files);
    reported(case, &all)
}

#[test]
fn a_class_that_takes_fields_from_what_cannot_be_read_is_left_alone() {
    let cases = [
        (
            "keys",
            "const KEYS = ['lines'] as const;\nexport class Order extends PickType(Base, KEYS) { lines: Line[]; }",
        ),
        ("mixin", "export class Order extends Mixed(Object) { lines: Line[]; }"),
        (
            "package",
            "import { Page } from '@company/dto';\nexport class Order extends Page { lines: Line[]; }",
        ),
        (
            "inner",
            "export class Order extends OmitType(PartialType(Base), ['total']) { lines: Line[]; }",
        ),
        (
            "decorated",
            "import { Deep } from './deep';\n@Deep() export class Order { lines: Line[]; }",
        ),
        ("generic", "export class Order<Line> { @IsArray() lines: Line[]; }"),
    ];
    for (case, text) in cases {
        let order = format!("{RULED}{BASE}{text}\n");
        assert_eq!(
            with_order(&format!("open-{case}"), &order, &[]),
            Vec::<String>::new(),
            "{case}"
        );
    }
    let picked =
        format!("{RULED}class Bare {{ {LINES} }}\nexport class Order extends PickType(Bare, ['lines']) {{}}\n");
    assert_eq!(
        with_order("open-picked", &picked, &[]),
        ["src/order.ts:5 nested and type"]
    );
}

#[test]
fn a_name_that_stands_for_something_else_is_not_a_class() {
    let order = order(LINES);
    let shadowed = |case: &str, line: &str| {
        let other = "import { IsInt } from 'class-validator';\nexport class Line { @IsInt() amount: number; }\n";
        with_order(case, &order, &[("src/line.ts", line), ("src/other.ts", other)])
    };
    let none = Vec::<String>::new();
    assert_eq!(
        shadowed(
            "shadow-interface",
            "export * from './other';\nexport interface Line { a: string }\n"
        ),
        none
    );
    assert_eq!(
        shadowed("shadow-enum", "export * from './other';\nexport enum Line { A }\n"),
        none
    );
    assert_eq!(
        shadowed("shadow-star", "export * from './other';\n"),
        ["src/order.ts:7 nested and type"]
    );
    let by_default = order.replace("{ Line }", "Line");
    let line =
        "import { IsInt } from 'class-validator';\nclass Line { @IsInt() amount: number; }\nexport default Line;\n";
    assert_eq!(
        with_order("default-name", &by_default, &[("src/line.ts", line)]),
        ["src/order.ts:7 nested and type"]
    );
    let starred = [("src/line.ts", "export * from './other';\n"), ("src/other.ts", line)];
    assert_eq!(with_order("default-star", &by_default, &starred), none);
}

#[test]
fn files_that_pass_names_on_in_circles_are_read_once() {
    let names: Vec<String> = (0..24).map(|index| format!("src/dto/part{index}.ts")).collect();
    let stars: String = (0..24)
        .map(|index| format!("export * from './part{index}';\n"))
        .collect();
    let line = "export * from './dto';\nimport { Line } from './dto';\nexport { Line as Other, Line };\n";
    let mut extra = vec![("src/line.ts", line), ("src/dto/index.ts", stars.as_str())];
    extra.extend(
        names
            .iter()
            .map(|name| (name.as_str(), "export * from './index';\nexport * from '../line';\n")),
    );
    assert_eq!(with_order("circle", &order(LINES), &extra), Vec::<String>::new());
}

#[test]
fn a_class_handed_to_a_check_is_left_alone() {
    let calls = [
        ("call", "check(Line, value);"),
        ("pipe", "new ParseArrayPipe({ items: Line }).transform(value);"),
        (
            "package",
            "import * as rules from 'class-validator';\nrules.validateOrReject(new Line());",
        ),
    ];
    for (case, call) in calls {
        let text = format!("import {{ Line }} from './line';\n{call}\n");
        let found = with_order(&format!("handed-{case}"), &order(LINES), &[("src/check.ts", &text)]);
        assert_eq!(found, Vec::<String>::new(), "{case}");
    }
    let mapped = "import { Line } from './line';\nexport class Part extends PartialType(Line) {}\n";
    let bound = "class A { all(@Body(new ParseArrayPipe({ items: Line })) lines: Line[]) {} }\n";
    let found = with_order(
        "handed-mapped",
        &order(LINES),
        &[("src/part.ts", mapped), ("src/bound.ts", bound)],
    );
    assert_eq!(found, ["src/order.ts:7 nested and type"]);
}

#[test]
fn a_field_the_pipe_drops_or_refuses_is_not_followed() {
    let line = "import { IsArray, IsInt } from 'class-validator';
import { Deep } from './deep';
export class Line { @IsArray() deeps: Deep[]; }
";
    let deep = "import { IsInt } from 'class-validator';\nexport class Deep { @IsInt() amount: number; }\n";
    let run = |case: &str, options: &str, field: &str| {
        let (main, controller, order) = (main_with(options), controller("@Body() order: Order"), order(field));
        let files = [
            ("src/main.ts", main.as_str()),
            ("src/orders.controller.ts", controller.as_str()),
            ("src/order.ts", order.as_str()),
            ("src/line.ts", line),
            ("src/deep.ts", deep),
        ];
        reported(case, &files)
    };
    let none = Vec::<String>::new();
    assert_eq!(run("deep-dropped", "{ whitelist: true }", "line: Line;"), none);
    assert_eq!(run("deep-transformed", "", "@Transform(read) line: Line;"), none);
    assert_eq!(
        run(
            "deep-refused",
            "{ forbidUnknownValues: true }",
            "@ValidateNested() line: Line;"
        ),
        none
    );
    let built = "@ValidateNested() @Type(() => Line) line: Line;";
    assert_eq!(run("deep-followed", "", built), ["src/line.ts:3 nested and type"]);
}

#[test]
fn a_wrapper_without_rules_of_its_own_is_followed() {
    let order = order("@ValidateNested() @Type(() => Line) line: Line;");
    let line = "import { ValidateNested } from 'class-validator';
import { Deep } from './deep';
export class Line { @ValidateNested() deep: Deep; }
";
    let deep = "import { IsInt } from 'class-validator';\nexport class Deep { @IsInt() amount: number; }\n";
    let found = with_order("wrapper", &order, &[("src/line.ts", line), ("src/deep.ts", deep)]);
    assert_eq!(found, ["src/line.ts:3 type"]);
}

#[test]
fn settings_that_drop_fields_or_come_from_elsewhere_count() {
    let none = Vec::<String>::new();
    let exposed = main_with("{ transformOptions: { excludeExtraneousValues: true } }");
    assert_eq!(field("exposed-not", &exposed, LINES), none);
    let answer = format!("{}const answer = {{ excludeExtraneousValues: true }};\n", MAIN.1);
    assert_eq!(
        field("exposed-answer", &answer, LINES),
        ["src/order.ts:7 nested and type"]
    );
    let package = format!("import {{ options }} from '@company/config';\n{}", main_with("options"));
    assert_eq!(field("options-package", &package, "line: Line;"), none);
    assert_eq!(
        field("options-package-type", &package, "@ValidateNested() line: Line;"),
        none
    );
    assert_eq!(
        field("options-package-ruled", &package, LINES),
        ["src/order.ts:7 nested and type"]
    );
    let off = main_with("{ transformOptions: { enableImplicitConversion: false }, forbidUnknownValues: false }");
    assert_eq!(
        field("options-off", &off, "@ValidateNested() line: Line;"),
        ["src/order.ts:7 type"]
    );
}

#[test]
fn the_message_says_what_the_settings_do_to_the_value() {
    let said = |case: &str, options: &str, import: &str| {
        let (main, controller) = (main_with(options), controller("@Body() order: Order"));
        let order = order("@ValidateNested() line: Line;").replace("import { Line }", import);
        let files = [
            ("src/main.ts", main.as_str()),
            LINE,
            ("src/orders.controller.ts", controller.as_str()),
            ("src/order.ts", order.as_str()),
        ];
        let row = answered(case, &files)["findings"][0].clone();
        assert_eq!(row["column"], 21);
        row["message"].as_str().expect("message").to_string()
    };
    let import = "import { Line }";
    assert!(said("says-plain", "", import).contains("so a request with wrong values in it gets through"));
    assert!(said("says-drops", "{ whitelist: true }", import).contains("`whitelist` drops every value"));
    let refuses = "{ whitelist: true, forbidNonWhitelisted: true }";
    assert!(said("says-refuses", refuses, import).contains("`forbidNonWhitelisted` refuses every value"));
    assert!(said("says-import", "", "import type { Line }").contains("import `Line` without `type`"));
}

#[test]
fn only_a_pipe_that_stands_before_the_handler_counts() {
    let order = order(LINES);
    let run = |case: &str, main: &str, controller: &str| {
        let files = [
            ("src/main.ts", main),
            LINE,
            ("src/orders.controller.ts", controller),
            ("src/order.ts", &order),
        ];
        reported(case, &files)
    };
    let plain = controller("@Body() order: Order");
    let imported = plain.replace("UsePipes,", "UsePipes, ValidationPipe, Get,");
    let elsewhere = format!("{imported}class Other {{ @Get() @UsePipes(new ValidationPipe()) other() {{}} }}\n");
    let commented = START.replace("  await", "  // app.useGlobalPipes(new ValidationPipe());\n  await");
    let none = Vec::<String>::new();
    assert_eq!(run("pipe-elsewhere", START, &elsewhere), none);
    assert_eq!(run("pipe-commented", &commented, &plain), none);
    let found = ["src/order.ts:7 nested and type"];
    let own = |from: &str, to: &str| imported.replace(from, to);
    assert_eq!(
        run(
            "pipe-method",
            START,
            &own("@Post()", "@UsePipes(new ValidationPipe()) @Post()")
        ),
        found
    );
    assert_eq!(
        run(
            "pipe-class",
            START,
            &own("@Controller(", "@UsePipes(ValidationPipe)\n@Controller(")
        ),
        found
    );
    assert_eq!(
        run(
            "pipe-parameter",
            START,
            &own("@Body()", "@Body(new ValidationPipe({ transform: true }))")
        ),
        found
    );
    assert_eq!(
        run(
            "pipe-other",
            MAIN.1,
            &own("@Controller(", "@UsePipes(OrderPipe)\n@Controller(")
        ),
        none
    );
}

#[test]
fn a_decorator_that_puts_a_pipe_on_the_handler_counts_for_lists() {
    let run = |case: &str, decorator: &str| {
        let controller = controller("@Body() lines: Line[]")
            .replace("@Post()", "@Wrapped() @Post()")
            .replace(
                "import { Line }",
                "import { Wrapped } from './decorators';\nimport { Line }",
            );
        let files = [
            MAIN,
            LINE,
            ("src/orders.controller.ts", controller.as_str()),
            ("src/decorators/index.ts", "export * from './wrapped';\n"),
            ("src/decorators/wrapped.ts", decorator),
        ];
        reported(case, &files)
    };
    let pipes = "export const Wrapped = () => applyDecorators(UsePipes(new ParseArrayPipe({ items: Object })));\n";
    assert_eq!(run("wrapped-pipe", pipes), Vec::<String>::new());
    let public = "export const Wrapped = () => SetMetadata('public', true);\n";
    assert_eq!(run("wrapped-plain", public), ["src/orders.controller.ts:8 list"]);
}

#[test]
fn an_application_that_may_be_set_up_elsewhere_is_left_alone() {
    let main = |import: &str| format!("{import}\n{START}");
    let imports = [
        ("package", "import { setupApp } from 'company-nest';"),
        ("default", "import setupApp from '@company/nest';"),
        ("whole", "import * as kit from '@company/kit';"),
        ("bare", "import '@company/kit/register';"),
        ("unlisted", "import { setup } from './setup';"),
    ];
    for (case, import) in imports {
        let found = without_pipe(&format!("setup-{case}"), &[("src/main.ts", &main(import))]);
        assert_eq!(found, Vec::<String>::new(), "{case}");
    }
    let script = "exports.setup = (app) => app.useGlobalPipes(new ValidationPipe());\n";
    for file in ["src/setup.js", "example/setup.ts"] {
        let found = without_pipe("setup-other-file", &[("src/main.ts", START), (file, script)]);
        assert_eq!(found, Vec::<String>::new(), "{file}");
    }
    let known = main("import helmet from 'helmet';\nimport { join } from 'node:path';");
    assert_eq!(
        without_pipe("setup-known", &[("src/main.ts", &known)]),
        ["src/main.ts:5 pipe"]
    );
}

#[test]
fn the_application_that_listens_is_named() {
    let seed = START.replace("  await app.listen(3000);\n", "");
    let files = [("scripts/seed.ts", seed.as_str()), ("src/start.ts", START)];
    assert_eq!(without_pipe("seed", &files), ["src/start.ts:3 pipe"]);
}

#[test]
fn rules_that_repeat_the_schema_do_not_count() {
    let line = |rule: &str| {
        format!(
            "import {{ IsInt, Min }} from 'class-validator';\nimport {{ Field, InputType }} from '@nestjs/graphql';\n\
             @InputType() export class Line {{ @Field() {rule} amount: number; }}\n"
        )
    };
    let run = |case: &str, rule: &str| with_order(case, &order(LINES), &[("src/line.ts", &line(rule))]);
    assert_eq!(run("schema-repeated", "@IsInt()"), Vec::<String>::new());
    assert_eq!(run("schema-more", "@Min(1)"), ["src/order.ts:7 nested and type"]);
}

#[test]
fn a_configuration_with_a_syntax_error_counts_as_one_without_options() {
    let (controller, order) = (controller("@Body() order: Order"), order(LINES));
    let files = |config| {
        [
            MAIN,
            LINE,
            ("src/orders.controller.ts", controller.as_str()),
            ("src/order.ts", order.as_str()),
            ("tsconfig.json", config),
        ]
    };
    let output = answered("config", &files("{ # broken\n}"));
    assert_eq!(output["findings"].as_array().expect("rows").len(), 1, "{output}");
    assert_eq!(output, answered("config", &files("{}")));
}
