"""archrules-expected.py <archunit+asm class path> <out.json> [<classes out dir>]

Compiles tests/fixtures/spring-arch (the stubs, the `main` sources, then the `unit` and `other` test sources) and the
rule classes of languages/java/gradle/archunit, runs ArchRules from the real ArchUnit on the compiled `main`, `unit`
and `other` classes with the stubs, the main and the test classes on its class path (as the Gradle step puts them),
and writes ArchRules' whole output to <out.json> (normally tests/expected/spring-arch.json).

The class path is the jars ArchRules needs, joined with ':': archunit 1.5.1, asm, asm-tree, asm-analysis 9.9 and
slf4j-api. The classes go to <classes out dir> when it is given (tests/fixtures/spring-arch-classes holds them:
`stubs/`, `main/`, `unit/` and `other/`), else to a temporary folder, so the committed class files and the expected
rows come from one compile. A second run without the stubs (no Spring on the class path) goes to <out>'s name with
`-no-spring` before `.json`. The `missing` sources are compiled for `main` to build against and then left off every
class path, so the `main` classes that extend them cannot be loaded, as with a library whose own dependencies are not on
the compile class path. ArchRules reads the project's role markers from tests/fixtures/spring-arch/roles.txt.
Needs JDK 21 (`javac`, `java`) on the path.
"""
import os, pathlib, shutil, subprocess, sys, tempfile

libraries, out = sys.argv[1], sys.argv[2]
here = pathlib.Path(__file__).resolve()
engine = here.parents[2]
fixture = engine / "tests" / "fixtures" / "spring-arch"
rules = sorted((engine.parent / "languages" / "java" / "gradle" / "archunit").rglob("*.java"))


def sources(folder):
    return [str(path) for path in sorted(folder.rglob("*.java"))]


with tempfile.TemporaryDirectory() as work:
    work = pathlib.Path(work)
    classes = pathlib.Path(sys.argv[3]).resolve() if len(sys.argv) > 3 else work / "classes"
    for kept in ("stubs", "main", "unit", "other"):
        shutil.rmtree(classes / kept, ignore_errors=True)
        (classes / kept).mkdir(parents=True)
    compiled_rules = work / "rules"
    compiled_rules.mkdir()
    javac = ["javac", "--release", "21", "-proc:none", "-nowarn", "-Xpkginfo:always"]
    subprocess.run(javac + ["-d", str(classes / "stubs")] + sources(fixture / "stubs"), check=True)
    missing = work / "missing"
    subprocess.run(javac + ["-cp", str(classes / "stubs"), "-d", str(missing)] + sources(fixture / "missing"), check=True)
    main_path = os.pathsep.join([str(classes / "stubs"), str(missing)])
    subprocess.run(javac + ["-cp", main_path, "-d", str(classes / "main")] + sources(fixture / "main"), check=True)
    tests_path = os.pathsep.join([str(classes / "stubs"), str(classes / "main")])
    for kind in ("unit", "other"):
        subprocess.run(javac + ["-cp", tests_path, "-d", str(classes / kind)] + sources(fixture / kind), check=True)
    subprocess.run(javac[:-1] + ["-cp", libraries, "-d", str(compiled_rules)] + [str(path) for path in rules], check=True)
    tests = [str(classes / "unit"), str(classes / "other")]
    path = os.pathsep.join([str(compiled_rules), libraries, str(classes / "stubs"), str(classes / "main")] + tests)
    roles = "-Dnitpicker.spring.roles=" + str(fixture / "roles.txt")
    run = ["java", roles, "-cp", path, "ArchRules", str(work / "arch.json"), str(classes / "main")] + tests
    subprocess.run(run, check=True)
    shutil.copyfile(work / "arch.json", out)
    bare = [part for part in run if part != str(classes / "stubs")]
    bare[bare.index("-cp") + 1] = os.pathsep.join([str(compiled_rules), libraries, str(classes / "main")] + tests)
    subprocess.run(bare, check=True)
    shutil.copyfile(work / "arch.json", out.removesuffix(".json") + "-no-spring.json")
print(open(out).read().count('"rule"'), "rows")
