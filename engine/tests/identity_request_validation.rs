//! What a finding is recognised by. `data.subject` names the place and not the words of the message, so an old finding
//! stays the same one while other code changes. Renamed and moved declarations are matched by the comparison itself.
mod request_validation;

use request_validation::{LINE, MAIN, answered, controller, main_with, order};

const START: &str = "import { NestFactory } from '@nestjs/core';
async function bootstrap() {
  const app = await NestFactory.create(AppModule);
  await app.listen(3000);
}
";

fn subjects(case: &str, files: &[(&str, &str)]) -> Vec<String> {
    let output = answered(case, files);
    let rows = output["findings"].as_array().expect("findings").iter();
    let mut subjects: Vec<String> = rows
        .map(|row| row["data"]["subject"].as_str().expect("subject").to_string())
        .collect();
    subjects.sort();
    subjects
}

fn of_field(case: &str, main: &str, field: &str, line: &str) -> Vec<String> {
    let (controller, order) = (controller("@Body() order: Order"), order(field));
    subjects(
        case,
        &[
            ("src/main.ts", main),
            ("src/line.ts", line),
            ("src/orders.controller.ts", &controller),
            ("src/order.ts", &order),
        ],
    )
}

fn of_parameter(case: &str, parameter: &str) -> Vec<String> {
    let controller = controller(parameter);
    let order = order("@IsString() name: string;");
    subjects(
        case,
        &[
            MAIN,
            LINE,
            ("src/orders.controller.ts", &controller),
            ("src/order.ts", &order),
        ],
    )
}

#[test]
fn a_field_is_named_by_its_class_and_its_own_name() {
    let both = "@IsArray() lines: Line[];\n  @ValidateNested() first: Line;";
    assert_eq!(
        of_field("subject-field", MAIN.1, both, LINE.1),
        ["Order.first", "Order.lines"]
    );
}

#[test]
fn half_a_fix_leaves_the_same_finding() {
    let half = "@ValidateNested({ each: true }) lines: Line[];";
    assert_eq!(of_field("subject-half", MAIN.1, half, LINE.1), ["Order.lines"]);
}

#[test]
fn another_setting_of_the_pipe_leaves_the_same_finding() {
    let strips = main_with("{ whitelist: true, forbidNonWhitelisted: true }");
    let field = "@ValidateNested({ each: true }) lines: Line[];";
    assert_eq!(of_field("subject-setting", &strips, field, LINE.1), ["Order.lines"]);
}

#[test]
fn another_name_for_the_nested_class_leaves_the_same_finding() {
    let renamed = format!("{}export {{ Line as Row }};\n", LINE.1);
    let order = order("@IsArray() lines: Row[];").replace("{ Line }", "{ Row }");
    let controller = controller("@Body() order: Order");
    let files = [
        MAIN,
        ("src/line.ts", renamed.as_str()),
        ("src/orders.controller.ts", controller.as_str()),
        ("src/order.ts", order.as_str()),
    ];
    assert_eq!(subjects("subject-renamed", &files), ["Order.lines"]);
}

#[test]
fn a_parameter_is_named_by_its_handler_and_its_position() {
    assert_eq!(
        of_parameter("subject-list", "@Body() lines: Line[]"),
        ["OrdersController.create.0"]
    );
    assert_eq!(
        of_parameter("subject-list-named", "@Body('rows') rows: Line[]"),
        ["OrdersController.create.0"]
    );
    let second = "@Query('page') page: string, @Body() changes: Partial<Order>";
    assert_eq!(of_parameter("subject-second", second), ["OrdersController.create.1"]);
}

#[test]
fn an_application_stays_the_same_finding_when_it_takes_more_classes() {
    let order = order("@IsString() name: string;");
    let of = |case: &str, parameter: &str| {
        let controller = controller(parameter).replace("UsePipes, ParseArrayPipe, ", "");
        subjects(
            case,
            &[
                ("src/main.ts", START),
                LINE,
                ("src/orders.controller.ts", &controller),
                ("src/order.ts", &order),
            ],
        )
    };
    assert_eq!(of("subject-one", "@Body() order: Order"), ["application"]);
    assert_eq!(
        of("subject-more", "@Body() order: Order, @Query() line: Line"),
        ["application"]
    );
}

#[test]
fn a_connected_microservice_is_named_by_what_it_carries() {
    let main = START.replace("  await", "  app.connectMicroservice({ transport: 0 });\n  await");
    let controller = "import { Controller } from '@nestjs/common';
import { MessagePattern, Payload } from '@nestjs/microservices';
import { Line } from './line';
@Controller()
export class LinesController {
  @MessagePattern('add') add(@Payload() line: Line) {}
}
";
    let files = [
        ("src/main.ts", main.as_str()),
        LINE,
        ("src/lines.controller.ts", controller),
    ];
    assert_eq!(subjects("subject-messages", &files), ["messages"]);
}
