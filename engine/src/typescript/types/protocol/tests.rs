use super::*;

fn file(node: &str) -> Value {
    json!({ "fileName": "/p/a.ts", "path": "/p/a.ts", "contentHash": "h", "parseOptionsKey": "0", "scriptKind": 3, "nodeId": node })
}

#[test]
fn a_whole_symbol_gets_its_number_and_is_sent_back_whole() {
    let mut references = References::default();
    let mut answer = json!([{ "reference": { "kind": 0, "file": file("12"), "id": 7 }, "name": "a", "flags": 2 }]);
    references.read(&mut answer);
    assert_eq!(answer[0]["id"], 7);
    let mut question = json!({ "symbol": 7, "location": "3.80.#12./p/a.ts" });
    references.write(&mut question, 1, 2).expect("known");
    assert_eq!(question["symbol"], json!({ "kind": 0, "file": file("12"), "id": 7 }));
    assert_eq!(question["location"], "3.#12");
}

#[test]
fn a_short_symbol_becomes_its_number_and_borrows_the_file_of_another() {
    let mut references = References::default();
    let mut answer =
        json!({ "reference": { "kind": 0, "file": file("12"), "id": 7 }, "parent": { "id": 9, "file": "12" } });
    references.read(&mut answer);
    assert_eq!(answer["parent"], 9);
    let mut types = json!([{ "id": 4, "flags": 1, "symbol": { "id": 11 }, "aliasSymbol": { "id": 9, "file": "12" } }]);
    references.read(&mut types);
    assert_eq!(types, json!([{ "id": 4, "flags": 1, "symbol": 11, "aliasSymbol": 9 }]));
    let mut question = json!({ "symbols": [9, 11] });
    references.write(&mut question, 5, 6).expect("known");
    assert_eq!(
        question["symbols"][0],
        json!({ "kind": 0, "file": file("12"), "id": 9 })
    );
    assert_eq!(
        question["symbols"][1],
        json!({ "kind": 1, "snapshot": 5, "project": 6, "id": 11 })
    );
}

#[test]
fn a_symbol_never_sent_is_refused() {
    let references = References::default();
    let error = references.write(&mut json!({ "symbol": 3 }), 1, 1).unwrap_err();
    assert!(error.contains("symbol 3"));
}

#[test]
fn other_objects_and_texts_stay_as_they_are() {
    let mut references = References::default();
    let mut answer = json!({ "id": 3, "declaration": "1.80.#4./p/a.ts", "symbol": { "id": 2, "flags": 1 } });
    let before = answer.clone();
    references.read(&mut answer);
    assert_eq!(answer, before);
    let mut question = json!({ "name": "1.2.#3.x", "type": 3, "locations": ["1.2.#3.x", "4.5.#3.x"] });
    references.write(&mut question, 1, 1).expect("nothing to change");
    assert_eq!(
        question,
        json!({ "name": "1.2.#3.x", "type": 3, "locations": ["1.#3", "4.#3"] })
    );
}

#[test]
fn forgotten_symbols_are_refused() {
    let mut references = References::default();
    let reference = json!({ "kind": 0, "file": file("12"), "id": 7 });
    references.read(&mut json!({ "reference": reference, "parent": { "id": 9, "file": "12" } }));
    assert_eq!(references.remembered(), 3);
    references.forget();
    assert_eq!(references.remembered(), 0);
    assert!(references.write(&mut json!({ "symbol": 7 }), 1, 1).is_err());
}
