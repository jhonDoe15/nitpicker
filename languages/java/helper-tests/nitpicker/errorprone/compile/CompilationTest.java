package nitpicker.errorprone.compile;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.source.util.JavacTask;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import javax.tools.Diagnostic;
import javax.tools.JavaFileObject;
import nitpicker.errorprone.Parsed;
import nitpicker.errorprone.Parsed.Found;
import nitpicker.errorprone.flags.CrashSite;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class CompilationTest {
  private static final JavaFileObject FILE = Parsed.source("file:///A.java", "a\nb\n}");
  private static final JavaFileObject IN_JAR = Parsed.source("string:///B.java", "class B {}");
  private static final String CRASH = "compiler.err.error.prone.crash";

  private static Outcome outcome(Found... found) {
    return Compilation.outcome(List.of(found), new SourceNotes(true));
  }

  private static Found error(JavaFileObject source, String code, String message) {
    return new Found(source, code, message, Diagnostic.Kind.ERROR, 0, 0);
  }

  @Test
  void keepsFindingsInFilesAndLeavesOtherWarningsOut() {
    Outcome outcome =
        outcome(
            Found.warning(FILE, "[A] \"q\" \\ \t", 0, 5),
            Found.warning(IN_JAR, "[A] in a jar", 0),
            Found.warning(null, "[A] nowhere", 0),
            new Found(FILE, null, "deprecated", Diagnostic.Kind.NOTE, 0, 0));

    assertEquals(
        List.of(
            "{\"file\":\"/A.java\",\"line\":1,\"endLine\":3,\"column\":1,\"position\":0,"
                + "\"kind\":\"WARNING\",\"message\":\"[A] \\\"q\\\" \\\\ \\"
                + "u0009\","
                + "\"classAnnotations\":[]}"),
        outcome.entries());
    assertEquals(List.of(), outcome.errors());
  }

  @Test
  void endsAFindingWithoutAnEndOnItsFirstLine() {
    String entry = outcome(Found.warning(FILE, "[A] a", 0, Diagnostic.NOPOS)).entries().getFirst();

    assertTrue(entry.contains("\"line\":1,\"endLine\":1,"));
  }

  @Test
  void notesACrashByItsCheckAndFile() {
    Outcome outcome =
        outcome(
            error(FILE, CRASH, "BugPattern: Bad\nStack Trace:\n  java.lang.Error: x\n  at y"),
            error(FILE, CRASH, "BugPattern: Bad\nagain"),
            error(FILE, CRASH, "BugPattern: Worse"),
            error(FILE, CRASH, "no check"),
            error(null, CRASH, "BugPattern: Placeless"));

    assertEquals(
        List.of(new CrashSite("Bad", "/A.java"), new CrashSite("Worse", "/A.java")),
        List.copyOf(outcome.crashes().keySet()));
    List<String> entries = List.copyOf(outcome.crashes().values());
    assertTrue(
        entries.getFirst().startsWith("{\"crash\":\"Bad\",\"cause\":\"java.lang.Error: x\","));
    assertTrue(entries.getLast().startsWith("{\"crash\":\"Worse\",\"cause\":\"\",\"file\":"));
    assertEquals(List.of("/A.java:1: no check", "BugPattern: Placeless"), outcome.errors());
  }

  @Test
  void saysWhenJavacFailsWithoutAnError() {
    Outcome nothing = outcome();
    Outcome error = outcome(error(IN_JAR, "compiler.err.x", "broken"));
    Path file = Path.of("main.args");

    assertEquals(nothing, new Compilation(nothing, true).outcomeOf(file));
    assertEquals(
        List.of("string:///B.java:1: broken"),
        new Compilation(error, false).outcomeOf(file).errors());
    assertEquals(
        List.of("javac failed on main.args without reporting an error"),
        new Compilation(nothing, false).outcomeOf(file).errors());
  }

  @Test
  void readsSourcesAsUtf8WhenTheBuildSetsNoEncoding(@TempDir Path root) throws IOException {
    Path source = Files.writeString(root.resolve("A.java"), "class A { int ü = \"\"; }");
    List<String> options = List.of("-d", root.toString(), "-Xlint:none");

    Compilation compilation = Compilation.of(options, List.of(source.toString()));

    assertFalse(compilation.compiled());
    assertEquals(1, compilation.outcome().errors().size());
  }

  @Test
  void recordsTheClassesAndStatementsOfFilesOnly() throws IOException {
    JavaFileObject file =
        Parsed.source("file:///A.java", "@Deprecated class A { void a() { class L {} ; } }");
    SourceNotes notes = new SourceNotes(true);
    JavacTask task =
        Parsed.task(
            List.of("-proc:none"),
            file,
            IN_JAR,
            Parsed.source("file:///package-info.java", "package p;"));
    ClassRecorder.record(task, notes);
    task.analyze();

    assertEquals(Set.of("/A.java"), notes.classes().keySet());
    assertEquals(List.of("java.lang.Deprecated"), notes.annotationsAt("/A.java", 0));
    assertEquals(List.of(), notes.annotationsAt("/A.java", 100));
    assertEquals(47, notes.endOf("/A.java", Found.warning(file, "", 31, 32)));
  }
}
