use super::super::kept;
use super::Transpile;

/// The module names the CommonJS emit of the source keeps, or why the engine does not say.
fn kept(source: &str) -> Result<Vec<String>, String> {
    let transpile = Transpile::parse("cjs,verbatim").expect("a known setup");
    crate::typescript::with_parsed("a.mts", source, |parsed| {
        let kept = kept::transpiled(parsed, &transpile, "a.mts")?;
        Ok(kept.into_iter().map(|(name, _)| name).collect())
    })
}

#[test]
fn a_local_require_or_define_keeps_its_calls() {
    let required = "const require = createRequire(import.meta.url);\nrequire('./a');\n";
    assert_eq!(kept(required), Ok(vec!["./a".to_string()]));
    let listed = "const require = make();\nrequire('./a');\nexport { require };\n";
    assert_eq!(kept(listed), Ok(vec!["./a".to_string()]));
    let defined = "function define(names: string[]) {}\ndefine(['./b']);\n";
    assert_eq!(kept(defined), Ok(vec!["./b".to_string()]));
}

#[test]
fn an_imported_or_exported_require_or_define_is_left_to_the_compiler() {
    let sources = [
        "import { require } from './load';\nrequire('./a');\n",
        "export const require = make();\nrequire('./a');\n",
        "import define from './define';\ndefine(['./b']);\n",
    ];
    for source in sources {
        assert!(kept(source).is_err(), "{source}");
    }
}

#[test]
fn a_decorated_file_under_legacy_decorators_is_left_to_the_compiler() {
    let transpile = Transpile::parse("legacy-decorators").expect("a known setup");
    let names = |source: &str| {
        crate::typescript::with_parsed("a.ts", source, |parsed| {
            let kept = kept::transpiled(parsed, &transpile, "a.ts")?;
            Ok::<_, String>(kept.into_iter().map(|(name, _)| name).collect::<Vec<_>>())
        })
    };
    let plain = "import { A } from './a';\nimport { B } from './b';\nexport class C { b: B; a = new A(); }\n";
    assert_eq!(names(plain), Ok(vec!["./a".to_string()]));
    let decorated = [
        "@dec export class C {}",
        "export class C { @dec field: string; }",
        "export class C { method(@dec value: string) {} }",
    ];
    for source in decorated {
        assert!(names(source).is_err(), "{source}");
    }
}

fn names_under(parts: &str, source: &str) -> Result<String, String> {
    let transpile = Transpile::parse(parts).expect("a known setup");
    let body = format!("import {{ d }} from './d';\nimport {{ T }} from './t';\nimport U from './u';\n{source}\n");
    crate::typescript::with_parsed("a.ts", &body, |parsed| {
        let kept = kept::transpiled(parsed, &transpile, "a.ts")?;
        Ok(kept.into_iter().map(|(name, _)| name).collect::<Vec<_>>().join(" "))
    })
}

#[test]
fn decorator_metadata_keeps_the_types_of_decorated_declarations() {
    let kept = [
        "class C { @d p: T; }",
        "class C { @d declare p: T; }",
        "@d class C { constructor(a: T) {} }",
        "class C { constructor(@d a: string, b: T) {} }",
        "class C { @d m(...a: T[]) {} }",
        "class C { @d m(): T { return null; } }",
        "class C { get x(): T { return null; } @d set x(v) {} }",
        "class C { @d p: T | T; }",
    ];
    for source in kept {
        assert_eq!(names_under("lowered,metadata,strict-nulls", source), Ok("./d ./t".to_string()), "{source}");
    }
    let dropped = [
        "class C { @d p: T | null; }",
        "class C { @d p: T[]; }",
        "class C { m(a: T): T { return a; } @d n() {} }",
        "class C<T> { @d p: T; }",
    ];
    for source in dropped {
        assert_eq!(names_under("lowered,metadata,strict-nulls", source), Ok("./d".to_string()), "{source}");
    }
    assert_eq!(names_under("lowered", "class C { @d p: T; }"), Ok("./d".to_string()));
}

#[test]
fn a_nullable_decorated_type_follows_strict_null_checks() {
    let source = "class C { @d p: T | null; }";
    assert_eq!(names_under("lowered,metadata,loose-nulls", source), Ok("./d ./t".to_string()));
    assert!(names_under("lowered,metadata", source).is_err());
    assert!(names_under("lowered", "@d(() => import('./lazy')) class C {}").is_err());
}
