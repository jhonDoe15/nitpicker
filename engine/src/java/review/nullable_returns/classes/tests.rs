use super::javadoc::documented_nullable;

fn documented(text: &str) -> Vec<(&str, u32)> {
    documented_nullable(text).into_keys().collect()
}

#[test]
fn reads_the_return_tag_of_the_method_after_the_comment() {
    assert_eq!(
        documented("/** @return null if absent */\n@A(1) public\n String find() {}"),
        [("find", 3)]
    );
    assert_eq!(
        documented("/**\n * @return the parent, or\n *   {@code null} */\nT up();"),
        [("up", 4)]
    );
}

#[test]
fn leaves_other_comments_alone() {
    let texts = [
        "/** @return null if absent\nString find() {}",
        "/**\n * @return the name\n ** @param key null if absent\n */\nString find(String key) {}",
        "/** Null if absent. */\nString find() {}",
        "/** @returns null if absent */\nString find() {}",
        "/** @return the value, never null if set */\nString find() {}",
        "/** @return null if the key is null */\nString find(String key) {}",
        "/** @return null if absent */\nString name = find();",
        "/** @return null if absent */\nFinder() {}",
    ];
    for text in texts {
        assert!(documented(text).is_empty(), "{text}");
    }
}
