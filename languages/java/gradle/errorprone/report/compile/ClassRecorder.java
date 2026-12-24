package nitpicker.errorprone.compile;

import com.sun.source.tree.ClassTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.StatementTree;
import com.sun.source.tree.Tree;
import com.sun.source.util.JavacTask;
import com.sun.source.util.SourcePositions;
import com.sun.source.util.TaskEvent;
import com.sun.source.util.TaskListener;
import com.sun.source.util.TreePathScanner;
import com.sun.source.util.Trees;
import java.util.ArrayDeque;
import java.util.Deque;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import javax.lang.model.element.Element;
import javax.lang.model.element.TypeElement;
import nitpicker.errorprone.generated.SourceFiles;

final class ClassRecorder implements TaskListener {
  private final Trees trees;
  private final SourceNotes notes;

  private ClassRecorder(Trees trees, SourceNotes notes) {
    this.trees = trees;
    this.notes = notes;
  }

  static void record(JavacTask task, SourceNotes notes) {
    task.addTaskListener(new ClassRecorder(Trees.instance(task), notes));
  }

  @Override
  public void finished(TaskEvent event) {
    if (event.getKind() == TaskEvent.Kind.ANALYZE
        && SourceFiles.isFile(event.getCompilationUnit().getSourceFile())) {
      SourceFiles.declaration(event, trees)
          .ifPresent(top -> new Spans(top.getCompilationUnit()).scan(top, null));
    }
  }

  private final class Spans extends TreePathScanner<Void, Void> {
    private final CompilationUnitTree unit;
    private final String file;
    private final SourcePositions positions = trees.getSourcePositions();

    Spans(CompilationUnitTree unit) {
      this.unit = unit;
      this.file = SourceFiles.path(unit.getSourceFile());
    }

    @Override
    public Void scan(Tree tree, Void unused) {
      if (notes.statementEnds() && tree instanceof StatementTree && !(tree instanceof ClassTree)) {
        notes.addStatement(file, start(tree), end(tree));
      }
      return super.scan(tree, null);
    }

    @Override
    public Void visitClass(ClassTree tree, Void unused) {
      List<String> annotations =
          Optional.ofNullable(trees.getElement(getCurrentPath()))
              .map(ClassRecorder::annotations)
              .orElse(List.of());
      notes.addClass(file, new SourceNotes.ClassSpan(start(tree), end(tree), annotations));
      return super.visitClass(tree, null);
    }

    private long start(Tree tree) {
      return positions.getStartPosition(unit, tree);
    }

    private long end(Tree tree) {
      return positions.getEndPosition(unit, tree);
    }
  }

  private static List<String> annotations(Element element) {
    Set<String> names = new LinkedHashSet<>();
    Deque<Element> open = new ArrayDeque<>(annotationTypes(element));
    while (!open.isEmpty()) {
      TypeElement type = (TypeElement) open.pop();
      String name = type.getQualifiedName().toString();
      if (!name.startsWith("java.lang.annotation.") && names.add(name)) {
        annotationTypes(type).reversed().forEach(open::push);
      }
    }
    return List.copyOf(names);
  }

  private static List<Element> annotationTypes(Element element) {
    return element.getAnnotationMirrors().stream()
        .map(mirror -> mirror.getAnnotationType().asElement())
        .toList();
  }
}
