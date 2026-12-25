//! What `ignored-falsy-value` reports and leaves alone. `« »` in a case marks the expression it reports; a case
//! without marks is silent.
mod marked_cases;

const COMMAND: &str = "ignored-falsy-value";

macro_rules! cases {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            let text = include_str!(concat!("ignored_falsy_value/", $file, ".txt"));
            marked_cases::assert_cases(COMMAND, stringify!($name), text);
        }
    };
}

cases!(
    a_change_that_cannot_set_zero_false_or_empty_is_reported,
    "reported/updates"
);
cases!(every_kind_of_caller_and_schema_is_known, "reported/callers");
cases!(a_default_that_replaces_a_given_value_is_reported, "reported/defaults");
cases!(
    a_given_value_that_is_refused_or_not_searched_for_is_reported,
    "reported/refused"
);
cases!(what_a_schema_allows_decides_over_the_name, "reported/schemas");
cases!(a_sign_that_zero_is_a_value_is_followed, "reported/zero");

cases!(a_value_that_is_tested_for_being_given_is_silent, "silent/handled");
cases!(
    a_field_where_zero_or_empty_makes_no_sense_is_silent,
    "silent/meaningless"
);
cases!(a_place_where_it_makes_no_difference_is_silent, "silent/no-difference");
cases!(code_that_does_not_show_enough_is_silent, "silent/unclear");
cases!(a_look_alike_that_is_right_is_silent, "silent/look-alikes");
cases!(
    a_shape_seen_in_applications_that_is_right_is_silent,
    "silent/from-applications"
);

cases!(
    right_and_wrong_places_of_an_express_shop_are_told_apart,
    "mixed/express-shop"
);
cases!(right_and_wrong_places_of_a_nest_app_are_told_apart, "mixed/nest-tasks");
cases!(shapes_found_by_review_are_told_apart, "mixed/seen-in-review");
cases!(more_shapes_found_by_review_are_told_apart, "mixed/seen-in-review-2");
cases!(shapes_found_by_a_second_review_are_told_apart, "mixed/seen-in-review-3");
cases!(shapes_found_by_a_third_review_are_told_apart, "mixed/seen-in-review-4");

fn said(group: &str, code: &str) -> String {
    let text = format!(
        "import {{ Item }} from './item.model.js';\nexport async function update(req, res) {{\n  \
         const item = await Item.findById(req.params.id);\n  {code}\n  res.json(await item.save());\n}}\n"
    );
    marked_cases::message(COMMAND, group, "src/items.js", &text)
}

#[test]
fn a_change_names_the_value_that_can_never_be_saved() {
    let number = "`req.body.stock` is saved only when it is truthy, so a given `0` is ignored and the old value \
                  stays. Test whether it was given: `req.body.stock !== undefined`.";
    let flag = "`req.body.isActive` is saved only when it is truthy, so a given `false` is ignored and the old value \
                stays. Test whether it was given: `req.body.isActive !== undefined`.";
    let text = "`req.body.description` is saved only when it is truthy, so a given empty text is ignored and the old \
                value stays. Test whether it was given: `req.body.description !== undefined`.";
    assert_eq!(
        said("number", "if (req.body.stock) item.stock = req.body.stock;"),
        number
    );
    assert_eq!(
        said("flag", "if (req.body.isActive) item.isActive = req.body.isActive;"),
        flag
    );
    assert_eq!(
        said(
            "text",
            "if (req.body.description) item.description = req.body.description;"
        ),
        text
    );
}

#[test]
fn an_or_is_answered_with_the_nullish_operator() {
    let kept = "`req.body.stock || item.stock` treats a given `0` as not given and keeps the old value. Write \
                `req.body.stock ?? item.stock`.";
    let replaced = "`req.body.stock || 10` treats a given `0` as not given and uses `10`. Write \
                    `req.body.stock ?? 10`.";
    assert_eq!(said("kept", "item.stock = req.body.stock || item.stock;"), kept);
    assert_eq!(said("replaced", "item.stock = req.body.stock || 10;"), replaced);
}

#[test]
fn a_default_of_true_is_said_to_be_always_true() {
    let expected = "`req.body.isActive || true` is always `true`, so a given `false` is ignored. Write \
                    `req.body.isActive ?? true`.";
    assert_eq!(said("always", "item.isActive = req.body.isActive || true;"), expected);
}

#[test]
fn a_refusal_says_that_the_value_was_given() {
    let expected = "`!req.body.stock` refuses a given `0` as if it was missing. Test whether it was given: \
                    `req.body.stock === undefined`.";
    assert_eq!(
        said(
            "refused",
            "if (!req.body.stock) return res.status(400).end('stock is missing');"
        ),
        expected
    );
}

#[test]
fn a_filter_says_what_nobody_can_ask_for() {
    let code =
        "const where = {}; if (req.body.completed) where.completed = req.body.completed; await Item.find(where);";
    let expected = "`req.body.completed` is searched for only when it is truthy, so a given `false` returns \
                    everything. Test whether it was given: `req.body.completed !== undefined`.";
    assert_eq!(said("filter", code), expected);
}

#[test]
fn a_number_read_from_text_is_not_answered_with_the_nullish_operator() {
    let expected = "`Number(req.query.minPrice) || 10` treats a given `0` as not given and uses `10`. `??` does not \
                    replace `NaN`, so test whether the text was given before it is converted.";
    assert_eq!(
        said("converted", "item.minPrice = Number(req.query.minPrice) || 10;"),
        expected
    );
}

#[test]
fn a_chain_is_answered_as_a_whole_because_the_two_operators_cannot_be_mixed() {
    let expected = "`req.body.stock || item.stock || 0` treats a given `0` as not given and keeps the old value. Write \
                    `req.body.stock ?? item.stock ?? 0`.";
    assert_eq!(
        said("chain", "item.stock = req.body.stock || item.stock || 0;"),
        expected
    );
}

#[test]
fn a_question_mark_is_answered_with_the_nullish_operator() {
    let expected = "`req.body.isActive ? req.body.isActive : item.isActive` treats a given `false` as not given and \
                    keeps the old value. Write `req.body.isActive ?? item.isActive`.";
    let code = "item.isActive = req.body.isActive ? req.body.isActive : item.isActive;";
    assert_eq!(said("ternary", code), expected);
}

#[test]
fn a_value_that_becomes_undefined_is_answered_with_the_value_itself() {
    let expected = "`req.body.stock || undefined` leaves out a given `0`, so the old value stays. Write \
                    `req.body.stock`.";
    let code = "await prisma.item.update({ where: { id: 1 }, data: { stock: req.body.stock || undefined } });";
    assert_eq!(said("undefined", code), expected);
}

#[test]
fn a_block_that_does_more_is_not_simply_opened_for_false() {
    let expected = "`req.body.completed` is saved only when it is truthy, so a given `false` is ignored and the old \
                    value stays. Move the assignment out of this block and test there whether it was given: \
                    `req.body.completed !== undefined`.";
    let code = "if (req.body.completed) { item.completed = req.body.completed; item.completedAt = new Date(); }";
    assert_eq!(said("block", code), expected);
}

#[test]
fn a_test_with_two_exclamation_marks_is_answered_for_the_value() {
    let expected = "`req.body.stock` is saved only when it is truthy, so a given `0` is ignored and the old value \
                    stays. Test whether it was given: `req.body.stock !== undefined`.";
    assert_eq!(
        said("twice", "if (!!req.body.stock) item.stock = req.body.stock;"),
        expected
    );
}

#[test]
fn a_filter_over_all_fields_names_the_field_that_is_lost() {
    let text = "import pickBy from 'lodash/pickBy';\nimport { prisma } from './prisma';\ntype Changes = { theme?: \
                string; volume?: number };\nexport const muted = (changes: \
                Changes) => changes.volume === 0;\nexport const save = (id: string, changes: Changes) =>\n  \
                prisma.settings.update({ where: { id }, data: pickBy(changes) });\n";
    let expected = "`pickBy(changes)` drops a given `0` in `volume`, so the old value stays. Drop only the fields \
                    that are `undefined`.";
    assert_eq!(
        marked_cases::message(COMMAND, "dropped", "src/settings.ts", text),
        expected
    );
}
