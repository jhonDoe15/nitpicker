package nitpicker.errorprone.generated;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.source.tree.ClassTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.util.JavacTask;
import com.sun.source.util.TaskEvent;
import com.sun.source.util.TaskListener;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;
import javax.tools.Diagnostic;
import javax.tools.JavaFileObject;
import nitpicker.errorprone.Parsed;
import nitpicker.errorprone.Parsed.Found;
import nitpicker.errorprone.generated.positions.Move;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.Arguments;
import org.junit.jupiter.params.provider.MethodSource;

class GeneratedCodeTest {
  private static final JavaFileObject FILE = Parsed.source("file:///A.java", "class A  { }");
  private static final JavaFileObject IN_JAR = Parsed.source("string:///B.java", "class B { }");

  @Test
  void leavesOutFindingsOnAddedTreesButKeepsNullAway() {
    Added added = new Added(Map.of(0L, false, 3L, true), Map.of(8L, 0L));
    Found onAdded = Found.warning(FILE, "[Check] a", 0);
    Found shared = Found.warning(FILE, "[Check] a", 3);
    Found moved = Found.warning(FILE, "[Check] a", 8);
    Found nullAway = Found.warning(FILE, "[NullAway] a", 8);
    Found nullAwayInCode = Found.warning(FILE, "[NullAway] a", 3);
    Found inJar = Found.warning(IN_JAR, "[Check] a", 0);
    Found nowhere = Found.warning(null, "[Check] a", 0);
    Found javacs = new Found(FILE, null, "a", Diagnostic.Kind.ERROR, 0, 0);

    List<Diagnostic<? extends JavaFileObject>> kept =
        GeneratedCode.outside(
            List.of(onAdded, shared, moved, nullAway, nullAwayInCode, inJar, nowhere, javacs),
            Map.of("/A.java", added));

    assertEquals(
        List.of(
            shared, new MovedDiagnostic(nullAway, 0, 1, 1), nullAwayInCode, inJar, nowhere, javacs),
        kept);
  }

  static Stream<Arguments> positions() {
    return Stream.of(
        Arguments.of("ab\tc", 3, 1, 9),
        Arguments.of("a\r\nb", 2, 1, 2),
        Arguments.of("a\r\nb", 3, 2, 1),
        Arguments.of("a\rb\nc", 5, 3, 2),
        Arguments.of("a\r", 9, 2, 1),
        Arguments.of("a\rb", 2, 2, 1));
  }

  @ParameterizedTest
  @MethodSource("positions")
  void countsLinesAndColumnsAsJavacDoes(String text, long at, long line, long column) {
    Found found = Found.warning(Parsed.source("file:///A.java", text), "[NullAway] a", 0);

    Diagnostic<JavaFileObject> moved = MovedDiagnostic.of(found, at);

    assertEquals(List.of(line, column), List.of(moved.getLineNumber(), moved.getColumnNumber()));
    assertEquals(
        List.of(at, at, at),
        List.of(moved.getPosition(), moved.getStartPosition(), moved.getEndPosition()));
    assertEquals(found.code(), moved.getCode());
  }

  @Test
  void recordsAFileOnceWhenAllItsClassesAreAnalyzed() throws IOException {
    JavaFileObject two =
        Parsed.source(
            "file:///T.java",
            "import java.util.List;; import java.util.Set; class T {}  ; class U {}");
    JavacTask task = Parsed.task(List.of("-proc:none", "--release", "17"), two, IN_JAR);
    GeneratedRecorder recorder = new GeneratedRecorder(task, List.of("-proc:none"));
    List<Boolean> known = new ArrayList<>();
    task.addTaskListener(
        new TaskListener() {
          @Override
          public void finished(TaskEvent event) {
            recorder.finished(event);
            Added first = recorder.generated().get("/T.java");
            recorder.finished(event);
            assertSame(first, recorder.generated().get("/T.java"));
            known.add(recorder.generated().containsKey("/T.java"));
          }
        });

    task.analyze();

    assertEquals(Set.of("/T.java"), recorder.generated().keySet());
    assertTrue(known.contains(false));
  }

  @Test
  void leavesAGeneratedMemberThatStartsAtItsOwnPosition() throws IOException {
    CompilationUnitTree unit = Parsed.unit("class A { @SuppressWarnings(\"all\") A()  {} }");
    ClassTree type = (ClassTree) unit.getTypeDecls().getFirst();
    MethodTree constructor = (MethodTree) type.getMembers().getFirst();
    new Move(constructor.getModifiers(), -1).undo();

    assertEquals(List.of(), AddedTrees.in(unit, List.of("-proc:none")).moves());
  }

  @Test
  void takesATreeWithoutAPositionForNoPlace() throws IOException {
    CompilationUnitTree unit = Parsed.unit("class A { A() {} }");
    ClassTree type = (ClassTree) unit.getTypeDecls().getFirst();
    new Move(type.getMembers().getFirst(), -1).undo();

    assertFalse(AddedTrees.in(unit, List.of("-proc:none")).added().places().containsKey(-1L));
  }
}
