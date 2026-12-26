//! FindBadCast2 casts guarded by `X.class.isInstance(v)`. SpotBugs 4.9.8 narrows `v` to `X` on the side where the
//! test holds, as for `v instanceof X`; the engine did not, so it missed an unconfirmed cast after a wider class
//! test, called an impossible cast after a sibling class test unconfirmed, and reported a cast the test confirms.
//! The expected lines are what SpotBugs 4.9.8 reports on the same source, compiled.
use std::process::Command;

fn findings(source: &str) -> Vec<(String, u64)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-class-tests-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("g/Gate.java");
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(path, source).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-low-priority", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<(String, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter_map(|finding| Some((finding["rule"].as_str()?.to_string(), finding["line"].as_u64()?)))
        .filter(|(rule, _)| rule.starts_with("BC_"))
        .collect();
    found.sort_unstable();
    found
}

const GATE: &str = "package g;

public class Gate {
    abstract static class Shape {
        abstract int sides();
    }

    static class Circle extends Shape {
        int sides() {
            return 0;
        }
    }

    static class Square extends Shape {
        int sides() {
            return 4;
        }
    }

    public int wider(Object value) {
        if (Shape.class.isInstance(value)) {
            Circle circle = (Circle) value;
            return circle.sides();
        }
        return -1;
    }

    public int same(Object value) {
        if (Circle.class.isInstance(value)) {
            Circle circle = (Circle) value;
            return circle.sides();
        }
        return -1;
    }

    public int sibling(Shape shape) {
        if (Square.class.isInstance(shape)) {
            Circle circle = (Circle) shape;
            return circle.sides();
        }
        return -1;
    }

    public int given(Shape shape, Class<? extends Shape> kind) {
        if (kind.isInstance(shape)) {
            Circle circle = (Circle) shape;
            return circle.sides();
        }
        return -1;
    }

    public int bare(Shape shape) {
        Circle circle = (Circle) shape;
        return circle.sides();
    }

    public int tested(Shape shape) {
        if (shape instanceof Square) {
            Circle circle = (Circle) shape;
            return circle.sides();
        }
        return -1;
    }

    public int matched(Shape shape) {
        if (shape instanceof Circle) {
            Circle circle = (Circle) shape;
            return circle.sides();
        }
        return -1;
    }

    public int sameShape(Shape shape) {
        if (Circle.class.isInstance(shape)) {
            Circle circle = (Circle) shape;
            return circle.sides();
        }
        return -1;
    }

    private int hidden(Object value) {
        if (Shape.class.isInstance(value)) {
            Circle circle = (Circle) value;
            return circle.sides();
        }
        return -1;
    }

    public int callsHidden(Object value) {
        return hidden(value);
    }
}
";

/// 22: Object tested as the abstract Shape, cast to Circle (unconfirmed). 38: tested as Square, cast to Circle
/// (impossible). 75: tested as Circle, cast to Circle (nothing). The instanceof twins (59, 67) and the bare and
/// Class-variable casts (46, 53) keep their findings; the private method (85) has none.
#[test]
fn class_is_instance_narrows_like_instanceof() {
    let expected = [
        ("BC_IMPOSSIBLE_CAST", 38),
        ("BC_IMPOSSIBLE_CAST", 59),
        ("BC_UNCONFIRMED_CAST", 22),
        ("BC_UNCONFIRMED_CAST", 46),
        ("BC_UNCONFIRMED_CAST", 53),
    ];
    assert_eq!(
        findings(GATE),
        expected
            .iter()
            .map(|(rule, line)| (rule.to_string(), *line))
            .collect::<Vec<_>>()
    );
}
