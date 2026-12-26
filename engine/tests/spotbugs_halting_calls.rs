//! A call to a method that never returns normally ends the path for the null-pointer patterns, as it does in
//! SpotBugs 4.9.8: a dereference after `if (x == null) fail(...)` is not reported when `fail` only throws. The
//! expected lines are what SpotBugs 4.9.8 reports on the same sources, compiled.
use std::path::{Path, PathBuf};
use std::process::Command;

fn unique(case: &str) -> PathBuf {
    std::env::temp_dir().join(format!("nitpicker-spotbugs-halting-{case}-{}", std::process::id()))
}

fn write(dir: &Path, files: &[(&str, &str)]) {
    let _ = std::fs::remove_dir_all(dir);
    for (name, source) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, source).expect("write");
    }
}

/// The null-pointer findings of the engine on the files, with the library classes on the class path.
fn lines(case: &str, files: &[(&str, &str)], classes: Option<&Path>) -> Vec<(String, String, u64)> {
    let dir = unique(case);
    write(&dir, files);
    let out = dir.join("out.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.arg(&dir).args(["--rules", "_SpotBugs", "--out"]).arg(&out);
    if let Some(classes) = classes {
        command.arg("--classpath").arg(classes);
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<(String, String, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str().is_some_and(|rule| rule.starts_with("NP_")))
        .map(|finding| {
            let file = finding["file"]
                .as_str()
                .unwrap_or_default()
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_string();
            (
                file,
                finding["rule"].as_str().unwrap_or_default().to_string(),
                finding["line"].as_u64().expect("line"),
            )
        })
        .collect();
    found.sort();
    found
}

fn some_path(file: &str, line: u64) -> (String, String, u64) {
    (file.to_string(), "NP_NULL_ON_SOME_PATH".to_string(), line)
}

const GUARDS: &str = "package demo;

public class Guards {
    static void fail(String why) {
        throw new IllegalStateException(why);
    }

    static void failAgain(String why) {
        fail(why);
    }

    void refuse(String why) {
        throw new IllegalStateException(why);
    }

    static void warn(String why) {
        if (why.isEmpty()) {
            throw new IllegalStateException();
        }
    }
}
";

const USES: &str = "package demo;

public class Uses extends Guards {
    public String title;

    private static void stop(String why) {
        throw new IllegalArgumentException(why);
    }

    public static void here(Uses page) {
        if (page == null) {
            stop(\"missing\");
        }
        System.out.println(page.title);
    }

    public static void other(Uses page) {
        if (page == null) {
            Guards.fail(\"missing\");
        }
        System.out.println(page.title);
    }

    public static void twice(Uses page) {
        if (page == null) {
            failAgain(\"missing\");
        }
        System.out.println(page.title);
    }

    public void inherited(Uses page) {
        if (page == null) {
            refuse(\"missing\");
        }
        System.out.println(page.title);
    }

    public static void sometimes(Uses page) {
        if (page == null) {
            warn(\"missing\");
        }
        System.out.println(page.title);
    }

    static int size(String text) {
        return text.length();
    }

    public static int handed(String text) {
        if (text == null) {
            fail(\"missing\");
        }
        return size(text);
    }

    public static int handedAnyway(String text) {
        if (text == null) {
            System.out.println(\"missing\");
        }
        return size(text);
    }
}

class Loud extends Guards {
    @Override
    void refuse(String why) {
        System.out.println(why);
    }
}
";

#[test]
fn a_call_to_a_method_of_the_run_that_only_throws_ends_the_path() {
    let found = lines("run", &[("demo/Guards.java", GUARDS), ("demo/Uses.java", USES)], None);
    assert_eq!(
        found,
        vec![
            some_path("Uses.java", 42),
            ("Uses.java".to_string(), "NP_NULL_PARAM_DEREF".to_string(), 60)
        ]
    );
}

const GATE: &str = "package orchard;

public class Gate {
    public void deny(String why) {
        throw new IllegalStateException(why);
    }

    int viaThis(String s) {
        if (s == null) {
            deny(\"none\");
        }
        return s.length();
    }
}

class Soft extends Gate {
    @Override
    public void deny(String why) {
        System.out.println(why);
    }
}

class Keeper {
    int viaParam(Gate g, String s) {
        if (s == null) {
            g.deny(\"none\");
        }
        return s.length();
    }

    int viaSoft(Soft g, String s) {
        if (s == null) {
            g.deny(\"none\");
        }
        return s.length();
    }
}
";

const POST: &str = "package orchard;

public class Post {
    public void deny(String why) {
        throw new IllegalStateException(why);
    }
}

class Pillar extends Post {
    int viaThis(String s) {
        if (s == null) {
            deny(\"none\");
        }
        return s.length();
    }
}

class Fence extends Post {
    @Override
    public void deny(String why) {
        System.out.println(why);
    }
}
";

const ROOT: &str = "package orchard;

public class Root {
    public void deny(String why) {
        throw new IllegalStateException(why);
    }

    int viaThis(String s) {
        if (s == null) {
            deny(\"none\");
        }
        return s.length();
    }
}

class Middle extends Root {
}

class Leaf extends Middle {
    @Override
    public void deny(String why) {
        System.out.println(why);
    }
}

class Stern {
    public void deny(String why) {
        throw new IllegalStateException(why);
    }

    int viaThis(String s) {
        if (s == null) {
            deny(\"none\");
        }
        return s.length();
    }
}

class Sterner extends Stern {
    @Override
    public void deny(String why) {
        throw new IllegalArgumentException(why);
    }
}
";

/// SpotBugs 4.9.8 keeps the path going when a class of the run below the receiver's type overrides the throwing
/// method with one that returns (`Gate`, `Keeper`, and `Root` through a class in between); an override in a class
/// beside the receiver's type (`Fence`) or one that throws too (`Sterner`) leaves the path ended.
#[test]
fn a_call_that_may_run_an_override_that_returns_does_not_end_the_path() {
    let found = lines(
        "overrides",
        &[
            ("orchard/Gate.java", GATE),
            ("orchard/Post.java", POST),
            ("orchard/Root.java", ROOT),
        ],
        None,
    );
    assert_eq!(
        found,
        vec![
            some_path("Gate.java", 12),
            some_path("Gate.java", 28),
            some_path("Gate.java", 35),
            some_path("Root.java", 12)
        ]
    );
}

const HAULER: &str = "package quarry;

public class Hauler {
    public void dump(String why) {
        throw new IllegalStateException(why);
    }
}
";

const WIDE_HAULER: &str = "package quarry;

public class WideHauler extends Hauler {}
";

const OPEN_HAULER: &str = "package quarry;

public class OpenHauler extends WideHauler {
    @Override
    public void dump(String why) {
        System.out.println(why);
    }
}
";

const THIN_HAULER: &str = "package quarry;

public class ThinHauler extends Hauler {}
";

const CREW: &str = "package quarry;

public class Crew {
    int viaWide(WideHauler h, String s) {
        if (s == null) {
            h.dump(\"none\");
        }
        return s.length();
    }

    int viaThin(ThinHauler h, String s) {
        if (s == null) {
            h.dump(\"none\");
        }
        return s.length();
    }
}
";

/// The method and its overrides each in a file of their own: SpotBugs 4.9.8 keeps the path going through a
/// `WideHauler` (`OpenHauler` below it returns) and ends it through a `ThinHauler`. The call through the wider type
/// comes first, so what is kept for `Hauler.dump` must not carry that receiver's overrides to the later call.
#[test]
fn the_overrides_of_a_method_of_another_file_follow_each_receiver() {
    let files = [
        ("quarry/Hauler.java", HAULER),
        ("quarry/WideHauler.java", WIDE_HAULER),
        ("quarry/OpenHauler.java", OPEN_HAULER),
        ("quarry/ThinHauler.java", THIN_HAULER),
        ("quarry/Crew.java", CREW),
    ];
    assert_eq!(lines("across", &files, None), vec![some_path("Crew.java", 8)]);
}

const LATCH: &str = "package berth;

public class Latch {
    public void deny(String why) {
        throw new IllegalStateException(why);
    }
}

class SoftLatch extends Latch {
    @Override
    public void deny(String why) {
        System.out.println(why);
    }

    int viaSuper(String s) {
        if (s == null) {
            super.deny(\"here\");
        }
        return s.length();
    }

    int viaThis(String s) {
        if (s == null) {
            deny(\"here\");
        }
        return s.length();
    }

    class Inner {
        int viaOuterSuper(String s) {
            if (s == null) {
                SoftLatch.super.deny(\"inner\");
            }
            return s.length();
        }
    }
}

class HardLatch extends Latch {
    int viaSuperBeside(String s) {
        if (s == null) {
            super.deny(\"beside\");
        }
        return s.length();
    }
}

class LooseLatch extends Latch {
    @Override
    public void deny(String why) {
        super.deny(why);
    }

    int viaSuperOfLoose(String s) {
        if (s == null) {
            super.deny(\"loose\");
        }
        return s.length();
    }
}

class OpenLoose extends LooseLatch {
    @Override
    public void deny(String why) {
        System.out.println(why);
    }

    int viaThisOfOpen(String s) {
        if (s == null) {
            super.deny(\"open\");
        }
        return s.length();
    }
}
";

const MID_LATCH: &str = "package berth;

class Mid extends Latch {
    int viaSuperAbove(String s) {
        if (s == null) {
            super.deny(\"mid\");
        }
        return s.length();
    }
}

class Low extends Mid {
    @Override
    public void deny(String why) {
        System.out.println(why);
    }
}

class Relay extends Latch {
    void relay() {
        super.deny(\"relay\");
    }

    int viaRelay(String s) {
        if (s == null) {
            relay();
        }
        return s.length();
    }
}

class Firm extends Latch {
    @Override
    public void deny(String why) {
        super.deny(why);
    }
}

class FirmUser {
    int viaFirm(Firm g, String s) {
        if (s == null) {
            g.deny(\"firm\");
        }
        return s.length();
    }
}
";

const STIFF: &str = "package berth;

class Stiff extends Latch {
    void relay() {
        deny(\"stiff\");
    }

    int viaVirtualRelay(String s) {
        if (s == null) {
            relay();
        }
        return s.length();
    }
}

class Shut extends Latch {
    private void relay() {
        super.deny(\"shut\");
    }

    int viaPrivateRelay(String s) {
        if (s == null) {
            relay();
        }
        return s.length();
    }
}

class Plain {
    void stop(String why) {
        throw new IllegalStateException(why);
    }

    private void relay() {
        stop(\"plain\");
    }

    int viaPlainRelay(String s) {
        if (s == null) {
            relay();
        }
        return s.length();
    }
}

class Lone extends Plain {
    void relay() {
        super.stop(\"lone\");
    }

    int viaLoneRelay(String s) {
        if (s == null) {
            relay();
        }
        return s.length();
    }

    int viaLoneSuper(String s) {
        if (s == null) {
            super.stop(\"lone\");
        }
        return s.length();
    }
}
";

const MIX: &str = "package berth;

class Mix {
    static void fail(String why) {
        throw new IllegalStateException(why);
    }

    void relayToStatic() {
        fail(\"inst\");
    }

    static void relayToInstance(Plain p) {
        p.stop(\"static\");
    }

    static void relayToSuperish(Lone l) {
        l.stop(\"x\");
    }

    final void finalRelay(Plain p) {
        p.stop(\"final\");
    }

    int viaInstanceToStatic(String s) {
        if (s == null) {
            relayToStatic();
        }
        return s.length();
    }

    int viaStaticToInstance(Plain p, String s) {
        if (s == null) {
            relayToInstance(p);
        }
        return s.length();
    }

    int viaFinal(Plain p, String s) {
        if (s == null) {
            finalRelay(p);
        }
        return s.length();
    }

    private void privateToStatic() {
        fail(\"private\");
    }

    int viaPrivateToStatic(String s) {
        if (s == null) {
            privateToStatic();
        }
        return s.length();
    }
}
";

/// A `super.` call runs exactly the method it names, so SpotBugs 4.9.8 ends the path there whatever overrides it,
/// below the caller (`SoftLatch` itself, `Low` below `Mid`) or beside it (`HardLatch`), also through
/// `SoftLatch.super.` from an inner class. A plain call in the same class still may run the returning override
/// (`SoftLatch.viaThis`, line 26). A method whose body only makes such a `super.` call is taken to return
/// (`LooseLatch.deny` asked through `OpenLoose`, `Relay.relay`, `Firm.deny`).
#[test]
fn a_super_call_runs_only_the_method_it_names() {
    let found = lines(
        "supers",
        &[("berth/Latch.java", LATCH), ("berth/Mid.java", MID_LATCH)],
        None,
    );
    assert_eq!(
        found,
        vec![
            some_path("Latch.java", 26),
            some_path("Latch.java", 72),
            some_path("Mid.java", 28),
            some_path("Mid.java", 44)
        ]
    );
}

/// SpotBugs 4.9.8 passes a halt on only from a static method that calls a static method (`Guards.failAgain` in the
/// first test): an instance method that only calls one that always throws, through `this`, `super.` or a parameter,
/// or that only calls a static one, is taken to return, and so is a static method that only calls an instance one.
#[test]
fn only_a_static_method_that_calls_a_static_method_passes_a_halt_on() {
    let found = lines(
        "relays",
        &[
            ("berth/Latch.java", LATCH),
            ("berth/Stiff.java", STIFF),
            ("berth/Mix.java", MIX),
        ],
        None,
    );
    let relayed = [
        ("Stiff.java", 12),
        ("Stiff.java", 25),
        ("Stiff.java", 42),
        ("Stiff.java", 55),
        ("Mix.java", 28),
        ("Mix.java", 35),
        ("Mix.java", 42),
        ("Mix.java", 53),
    ];
    let mut expected: Vec<_> = relayed.iter().map(|(file, line)| some_path(file, *line)).collect();
    expected.extend([some_path("Latch.java", 26), some_path("Latch.java", 72)]);
    expected.sort();
    assert_eq!(found, expected);
}

const BASE: &str = "package kit;

public class Base {
    protected static void halt(Object body) {
        throw new IllegalStateException(\"halted\");
    }

    protected void stop(String why) {
        throw new IllegalArgumentException(why);
    }

    protected static void maybe(Object body) {
        if (body == null) {
            throw new IllegalStateException(\"none\");
        }
    }
}
";

const SHAPED: &str = "package kit;

public abstract class Shaped {
    public void bend(String name) {
        throw new IllegalStateException(name);
    }
}
";

const PAGES: &str = "package demo;

public class Pages extends kit.Base {
    public String title;

    public static void show(Pages page) {
        if (page == null) {
            halt(\"missing\");
        }
        System.out.println(page.title);
    }

    public void edit(Pages page) {
        if (page == null) {
            stop(\"missing\");
        }
        System.out.println(page.title);
    }

    public static void soft(Pages page) {
        if (page == null) {
            maybe(\"missing\");
        }
        System.out.println(page.title);
    }

    public static void bent(kit.Shaped shaped, Pages page) {
        if (page == null) {
            shaped.bend(\"missing\");
        }
        System.out.println(page.title);
    }
}
";

/// A library compiled from the sources, as a class folder named after the test, so tests running at once do not
/// share it.
fn library(case: &str, files: &[(&str, &str)]) -> PathBuf {
    let sources = unique(&format!("{case}-library-sources"));
    write(&sources, files);
    let classes = unique(&format!("{case}-library-classes"));
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    let listed: Vec<PathBuf> = files.iter().map(|(name, _)| sources.join(name)).collect();
    let compiled = Command::new(javac)
        .arg("-d")
        .arg(&classes)
        .args(&listed)
        .env_remove("JAVA_TOOL_OPTIONS")
        .status();
    assert!(compiled.expect("javac runs").success());
    let _ = std::fs::remove_dir_all(&sources);
    classes
}

#[test]
fn a_call_to_a_library_method_whose_code_never_returns_ends_the_path() {
    let classes = library("kit", &[("kit/Base.java", BASE), ("kit/Shaped.java", SHAPED)]);
    let found = lines("library", &[("demo/Pages.java", PAGES)], Some(&classes));
    let _ = std::fs::remove_dir_all(&classes);
    assert_eq!(found, vec![some_path("Pages.java", 24), some_path("Pages.java", 31)]);
}

const STALL: &str = "package stall;

public class Stall {
    public static void spin() {
        while (true) {
            Thread.onSpinWait();
        }
    }

    public static void boom() {
        throw new IllegalStateException();
    }

    public static void spinOrThrow(boolean b) {
        while (true) {
            if (b) {
                throw new IllegalStateException();
            }
        }
    }
}
";

const SPIN: &str = "package orchard;

public class Spin {
    static void spin() {
        while (true) {
            Thread.onSpinWait();
        }
    }

    static void boom() {
        throw new IllegalStateException();
    }

    static void spinOrThrow(boolean b) {
        while (true) {
            if (b) {
                throw new IllegalStateException();
            }
        }
    }

    int afterSpin(String s) {
        if (s == null) {
            spin();
        }
        return s.length();
    }

    int afterBoom(String s) {
        if (s == null) {
            boom();
        }
        return s.length();
    }

    int afterSpinOrThrow(String s, boolean b) {
        if (s == null) {
            spinOrThrow(b);
        }
        return s.length();
    }

    int afterLibrarySpin(String s) {
        if (s == null) {
            stall.Stall.spin();
        }
        return s.length();
    }

    int afterLibraryBoom(String s) {
        if (s == null) {
            stall.Stall.boom();
        }
        return s.length();
    }

    int afterLibrarySpinOrThrow(String s, boolean b) {
        if (s == null) {
            stall.Stall.spinOrThrow(b);
        }
        return s.length();
    }
}
";

/// SpotBugs 4.9.8 ends the path only at a method that always throws: after one that loops forever without throwing
/// the dereference is reported, in the run and in a library; after one that throws, or that loops until it throws,
/// it is not.
#[test]
fn a_call_to_a_method_that_only_loops_does_not_end_the_path() {
    let classes = library("stall", &[("stall/Stall.java", STALL)]);
    let found = lines("loops", &[("orchard/Spin.java", SPIN)], Some(&classes));
    let _ = std::fs::remove_dir_all(&classes);
    assert_eq!(found, vec![some_path("Spin.java", 26), some_path("Spin.java", 47)]);
}
