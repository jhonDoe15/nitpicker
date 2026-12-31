//! What a finding of `row-change-without-effect` says, what it is known by, and the library versions it holds for.
mod row_change;

use row_change::found;
use serde_json::Value;

const MONGOOSE: &str = "--- src/models/user.ts < mongoose\n";
const SEQUELIZE: &str = "--- src/connection.ts < connection\n--- src/models/user.ts < sequelize\n";

fn shown(query: &str, change: &str) -> String {
    format!(
        "--- src/users.ts\nimport {{ User }} from './models/user';\nexport async function show(req, res) {{\n  \
         const user = await User.{query};\n  {change};\n  res.json(user);\n}}\n"
    )
}

fn only(group: &str, files: &str) -> Value {
    let found = found(group, files);
    assert_eq!(found.len(), 1, "{found:?}");
    found[0].clone()
}

fn said(group: &str, model: &str, query: &str, change: &str) -> String {
    let finding = only(group, &format!("{model}{}", shown(query, change)));
    finding["message"].as_str().expect("message").to_string()
}

#[test]
fn a_delete_on_a_document_is_explained_with_both_ways_that_work() {
    let expected = "`delete` removes nothing here: `user` is a Mongoose document, which keeps `password` inside, so it \
                    stays in everything that is sent or saved. Delete it from a copy, `user.toObject()`. To remove it \
                    from the database as well, set it to `undefined` and save.";
    assert_eq!(
        said("document", MONGOOSE, "findById(req.params.id)", "delete user.password"),
        expected
    );
}

#[test]
fn a_delete_on_an_instance_is_explained_with_both_ways_that_work() {
    let expected = "`delete` removes nothing here: `user` is a Sequelize instance, which keeps `password` inside, so \
                    it stays in everything that is sent or saved. Delete it from a copy, `user.toJSON()`. To remove it \
                    from the database as well, set it to `null` and save.";
    assert_eq!(
        said("instance", SEQUELIZE, "findByPk(req.params.id)", "delete user.password"),
        expected
    );
}

#[test]
fn a_value_without_a_field_is_explained_with_the_schema_and_the_answer() {
    let document = "`token` is not in the schema of `User`, so the Mongoose document neither sends nor saves it. Add it \
                    to the schema, or send it beside a copy: `{ ...user.toObject(), token }`.";
    let instance = "`token` is not a column of `User`, so the Sequelize instance neither sends nor saves it. Add it to \
                    the model, or send it beside a copy: `{ ...user.toJSON(), token }`.";
    assert_eq!(
        said("field", MONGOOSE, "findById(req.params.id)", "user.token = sign(user)"),
        document
    );
    assert_eq!(
        said(
            "column",
            SEQUELIZE,
            "findByPk(req.params.id)",
            "user.token = sign(user)"
        ),
        instance
    );
}

#[test]
fn a_populated_row_is_named_as_the_code_names_it() {
    let query = "findById(req.params.id).populate('team')";
    let text = said("populated", MONGOOSE, query, "delete user.team.secret");
    assert!(
        text.contains("`user.team` is a Mongoose document, which keeps `secret` inside"),
        "{text}"
    );
    assert!(text.contains("`user.toObject()`"), "{text}");
}

#[test]
fn a_finding_is_known_by_the_model_and_the_field_so_that_a_renamed_variable_makes_no_new_one() {
    let of = |name: &str| {
        let code = shown("findById(req.params.id)", "delete user.password").replace("user =", &format!("{name} ="));
        let code = code
            .replace("delete user.", &format!("delete {name}."))
            .replace("(user)", &format!("({name})"));
        only(name, &format!("{MONGOOSE}{code}"))
    };
    let (before, after) = (of("user"), of("person"));
    assert_eq!(before["data"]["subject"], "User.password");
    assert_eq!(after["data"], before["data"]);
    let query = "findById(req.params.id).populate('team')";
    let inner = only(
        "inner",
        &format!("{MONGOOSE}{}", shown(query, "delete user.team.secret")),
    );
    assert_eq!(inner["data"]["subject"], "Team.secret");
}

/// How many of the two changes, a delete and an unknown field, are reported with these packages.
fn count(group: &str, versions: &str, model: &str, query: &str) -> usize {
    let changes = "delete user.password;\n  user.token = req.token";
    found(
        group,
        &format!("--- versions\n{versions}\n{model}{}", shown(query, changes)),
    )
    .len()
}

#[test]
fn every_mongoose_version_that_was_tried_is_reported() {
    for version in [
        "4.0.0", "4.13.21", "5.0.0", "5.13.23", "6.0.0", "6.13.15", "7.8.17", "8.24.15", "9.13.6",
    ] {
        let found = count(
            version,
            &format!("mongoose {version}"),
            MONGOOSE,
            "findById(req.params.id)",
        );
        assert_eq!(found, 2, "mongoose {version}");
    }
}

#[test]
fn every_sequelize_version_that_was_tried_is_reported() {
    for version in ["4.0.0", "4.44.4", "5.1.0", "5.22.5", "6.1.0", "6.37.8"] {
        let found = count(
            &format!("sequelize-{version}"),
            &format!("sequelize {version}"),
            SEQUELIZE,
            "findByPk(req.params.id)",
        );
        assert_eq!(found, 2, "sequelize {version}");
    }
    let next = SEQUELIZE.replace("sequelize\n", "sequelize-core\n");
    let next = next.replace("connection\n", "connection-core\n");
    assert_eq!(
        count(
            "core",
            "@sequelize/core 7.0.0-alpha.48",
            &next,
            "findByPk(req.params.id)"
        ),
        2
    );
}

#[test]
fn a_version_that_nobody_tried_is_silent() {
    for version in ["2.9.10", "10.0.0", "11.2.0"] {
        let found = count(
            version,
            &format!("mongoose {version}"),
            MONGOOSE,
            "findById(req.params.id)",
        );
        assert_eq!(found, 0, "mongoose {version}");
    }
    for version in ["2.1.3", "8.0.0"] {
        let found = count(
            version,
            &format!("sequelize {version}"),
            SEQUELIZE,
            "findByPk(req.params.id)",
        );
        assert_eq!(found, 0, "sequelize {version}");
    }
}

#[test]
fn a_library_without_a_known_version_is_silent() {
    assert_eq!(
        count("no-mongoose", "express 5.1.0", MONGOOSE, "findById(req.params.id)"),
        0
    );
    assert_eq!(
        count("no-sequelize", "express 5.1.0", SEQUELIZE, "findByPk(req.params.id)"),
        0
    );
}

#[test]
fn the_version_of_one_library_says_nothing_about_the_other() {
    let both = "mongoose 10.0.0\nsequelize 6.37.8";
    assert_eq!(count("only-sequelize", both, SEQUELIZE, "findByPk(req.params.id)"), 2);
    assert_eq!(count("only-mongoose", both, MONGOOSE, "findById(req.params.id)"), 0);
}

#[test]
fn every_package_of_a_repository_is_judged_by_its_own_version() {
    let code = shown("findById(req.params.id)", "delete user.password");
    let package = |name: &str, version: &str| {
        let files = format!("--- versions\nmongoose {version}\n{MONGOOSE}{code}");
        files.replace("--- ", &format!("--- packages/{name}/"))
    };
    let rows = found(
        "packages",
        &format!("{}{}", package("shop", "8.9.5"), package("next", "10.0.0")),
    );
    let files: Vec<&str> = rows.iter().filter_map(|row| row["file"].as_str()).collect();
    assert_eq!(files, ["packages/shop/src/users.ts"]);
}
