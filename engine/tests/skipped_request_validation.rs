mod request_validation;

use request_validation::{LINE, MAIN, answered, controller, field, main_with, order, parameter, reported};

#[test]
fn a_nested_class_needs_both_decorators() {
    let cases = [
        ("list", "@IsArray() lines: Line[];", "nested and type"),
        ("typed", "@IsArray() @Type(() => Line) lines: Line[];", "nested"),
        ("one", "@IsOptional() line?: Line | null;", "nested and type"),
        ("bare", "line: Line;", "nested and type"),
        ("untyped", "@ValidateNested({ each: true }) lines: Array<Line>;", "type"),
        ("untyped-one", "@ValidateNested() line: Line;", "type"),
    ];
    for (case, text, expected) in cases {
        assert_eq!(
            field(case, MAIN.1, text),
            [format!("src/order.ts:7 {expected}")],
            "{case}"
        );
    }
}

#[test]
fn a_field_checked_another_way_is_left_alone() {
    let cases = [
        (
            "both",
            "@ValidateNested({ each: true }) @Type(() => Line) lines: Line[];",
        ),
        ("own", "@Checked() lines: Line[];"),
        (
            "transformed",
            "@IsArray() @Transform(({ value }) => value) lines: Line[];",
        ),
        ("text", "@IsString() line: Line;"),
        ("record", "lines: Record<string, Line>;"),
        ("static", "static line: Line;"),
    ];
    for (case, text) in cases {
        assert_eq!(field(case, MAIN.1, text), Vec::<String>::new(), "{case}");
    }
}

#[test]
fn the_settings_of_the_pipe_count() {
    let untyped = "@ValidateNested() line: Line;";
    let untyped_list = "@ValidateNested({ each: true }) lines: Line[];";
    let implicit = main_with("{ transformOptions: { enableImplicitConversion: true } }");
    let strict = main_with("{ forbidUnknownValues: true }");
    let strips = main_with("{ whitelist: true }");
    let none = Vec::<String>::new();
    assert_eq!(field("implicit", &implicit, untyped), none);
    assert_eq!(field("implicit-list", &implicit, untyped_list), ["src/order.ts:7 type"]);
    assert_eq!(field("strict", &strict, untyped_list), none);
    assert_eq!(field("strips", &strips, "line: Line;"), none);
    assert_eq!(
        field("strips-ruled", &strips, "@IsArray() lines: Line[];"),
        ["src/order.ts:7 nested and type"]
    );
}

#[test]
fn a_list_parameter_loses_its_class() {
    assert_eq!(
        parameter("bound-list", "@Body() lines: Line[]"),
        ["src/orders.controller.ts:7 list"]
    );
    assert_eq!(
        parameter("bound-part", "@Body('lines') lines: Line[]"),
        ["src/orders.controller.ts:7 list"]
    );
    let none = Vec::<String>::new();
    assert_eq!(
        parameter(
            "bound-piped",
            "@Body(new ParseArrayPipe({ items: Line })) lines: Line[]"
        ),
        none
    );
    assert_eq!(parameter("bound-texts", "@Body() lines: string[]"), none);
    assert_eq!(parameter("bound-one", "@Body() line: Line"), none);
}

#[test]
fn a_handler_with_its_own_pipe_is_left_alone() {
    let order = order("@IsArray() lines: Line[];");
    let piped = controller("@Body() order: Order").replace("@Post()", "@UsePipes(OrderPipe) @Post()");
    let given = controller("@Body(OrderPipe) order: Order");
    for (case, text) in [("method", &piped), ("parameter", &given)] {
        let files = [
            MAIN,
            LINE,
            ("src/orders.controller.ts", text.as_str()),
            ("src/order.ts", order.as_str()),
        ];
        assert_eq!(
            reported(&format!("own-pipe-{case}"), &files),
            Vec::<String>::new(),
            "{case}"
        );
    }
}

#[test]
fn an_application_without_a_pipe_checks_nothing() {
    let main = "import { NestFactory } from '@nestjs/core';
async function bootstrap() {
  const app = await NestFactory.create(AppModule);
}
";
    let controller = controller("@Body() line: Line").replace("UsePipes, ParseArrayPipe, ", "");
    let order = order("@IsString() name: string;");
    let with = |case: &str, extra: (&str, &str)| {
        let files = [
            ("src/main.ts", main),
            LINE,
            ("src/orders.controller.ts", &controller),
            ("src/order.ts", &order),
            extra,
        ];
        reported(case, &files)
    };
    assert_eq!(with("no-pipe", ("src/a.ts", "")), ["src/main.ts:3 pipe"]);
    let others = [
        ("own", "export class Check implements PipeTransform {}"),
        (
            "provided",
            "export const pipe = { provide: APP_PIPE, useClass: Check };",
        ),
        ("by-hand", "import { validateOrReject } from 'class-validator';"),
        (
            "package",
            "import { CompanyModule } from '@company/nest';\n@Module({ imports: [CompanyModule] })\nclass A {}",
        ),
    ];
    for (case, text) in others {
        assert_eq!(
            with(&format!("no-pipe-{case}"), ("src/a.ts", text)),
            Vec::<String>::new(),
            "{case}"
        );
    }
}

#[test]
fn fields_are_followed_through_other_classes() {
    let controller = "import { Body, Controller, Patch } from '@nestjs/common';
import { UpdateOrder, OrderHead, OrderRest } from './dto';
@Controller()
export class OrdersController {
  @Patch() update(@Body() order: UpdateOrder) {}
  @Patch() head(@Body() order: OrderHead) {}
}
";
    let update = "import { PartialType, OmitType } from '@nestjs/swagger';
import { Order } from '../order';
export class UpdateOrder extends PartialType(Order) {}
export class OrderHead extends OmitType(Order, ['lines'] as const) {}
";
    let order = order("@IsArray() lines: Line[];");
    let run = |case: &str, controller: &str| {
        reported(
            case,
            &[
                MAIN,
                LINE,
                ("src/orders.controller.ts", controller),
                ("src/dto/index.ts", "export * from './update';\n"),
                ("src/dto/update.ts", update),
                ("src/order.ts", &order),
            ],
        )
    };
    assert_eq!(run("partial", controller), ["src/order.ts:7 nested and type"]);
    assert_eq!(
        run("omitted", &controller.replace("order: UpdateOrder", "order: OrderHead")),
        Vec::<String>::new()
    );
}

#[test]
fn a_field_declared_again_keeps_the_first_decorators() {
    let order = "import { IsArray, ValidateNested } from 'class-validator';
import { Type } from 'class-transformer';
import { Line } from './line';
class Base {
  @ValidateNested({ each: true }) @Type(() => Line) lines: Line[];
}
export class Order extends Base {
  @IsArray() lines: Line[];
}
";
    let controller = controller("@Body() order: Order");
    let files = [
        MAIN,
        LINE,
        ("src/orders.controller.ts", controller.as_str()),
        ("src/order.ts", order),
    ];
    assert_eq!(reported("again", &files), Vec::<String>::new());
}

#[test]
fn a_nested_class_that_is_not_sent_in_full_is_left_alone() {
    let controller = controller("@Body() order: Order");
    let order = order("@IsArray() lines: Line[];");
    let lines = [
        ("stored", "@Entity() export class Line { @IsInt() amount: number; }", 0),
        ("unruled", "export class Line { amount: number; }", 0),
        (
            "reference",
            "export class Line { @IsInt() id: number; @IsInt() amount: number; }",
            0,
        ),
        ("key-only", "export class Line { @IsInt() id: number; }", 1),
        (
            "new-row",
            "export class Line { id?: number; @IsInt() amount: number; }",
            1,
        ),
    ];
    for (case, text, count) in lines {
        let text = format!("import {{ IsInt }} from 'class-validator';\nimport {{ Entity }} from 'typeorm';\n{text}\n");
        let files = [
            MAIN,
            ("src/orders.controller.ts", controller.as_str()),
            ("src/order.ts", order.as_str()),
            ("src/line.ts", text.as_str()),
        ];
        assert_eq!(reported(&format!("nested-{case}"), &files).len(), count, "{case}");
    }
}

#[test]
fn a_class_checked_by_hand_is_left_alone() {
    let controller = controller("@Body() order: Order");
    let order = order("@IsArray() lines: Line[];");
    let service = "import { validateOrReject } from 'class-validator';
import { Line } from './line';
export const check = (line: object) => validateOrReject(Object.assign(new Line(), line));
";
    let files = [
        MAIN,
        LINE,
        ("src/orders.controller.ts", controller.as_str()),
        ("src/order.ts", order.as_str()),
        ("src/check.ts", service),
    ];
    assert_eq!(reported("by-hand", &files), Vec::<String>::new());
}

#[test]
fn a_file_that_does_not_parse_is_handed_back() {
    let controller = controller("@Body() order: Order");
    let files = [
        MAIN,
        LINE,
        ("src/orders.controller.ts", controller.as_str()),
        ("src/order.ts", "export class {{{"),
    ];
    let output = answered("broken", &files);
    assert_eq!(output["handBacks"].as_array().expect("rows").len(), 1);
}
