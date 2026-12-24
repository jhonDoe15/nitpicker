package nitpicker.errorprone.generated;

import com.sun.source.tree.ClassTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.Tree;
import com.sun.source.util.JavacTask;
import com.sun.source.util.TaskEvent;
import com.sun.source.util.TaskListener;
import com.sun.source.util.TreePath;
import com.sun.source.util.Trees;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.errorprone.generated.positions.Move;

final class GeneratedRecorder implements TaskListener {
  private final JavacTask task;
  private final Trees trees;
  private final List<String> parseOptions;
  private final Map<String, Added> generated = new HashMap<>();
  private final Map<CompilationUnitTree, Set<Tree>> seen = new HashMap<>();
  private final Map<CompilationUnitTree, List<Move>> moves = new HashMap<>();
  private boolean restoring;

  GeneratedRecorder(JavacTask task, List<String> parseOptions) {
    this.task = task;
    this.trees = Trees.instance(task);
    this.parseOptions = parseOptions;
  }

  Map<String, Added> generated() {
    return generated;
  }

  @Override
  public void started(TaskEvent event) {
    if (!restoring) {
      restoring = true;
      task.addTaskListener(new Restorer());
    }
  }

  @Override
  public void finished(TaskEvent event) {
    CompilationUnitTree unit = event.getCompilationUnit();
    if (event.getKind() != TaskEvent.Kind.ANALYZE || !SourceFiles.isFile(unit.getSourceFile())) {
      return;
    }
    Tree analyzed = SourceFiles.declaration(event, trees).map(TreePath::getLeaf).orElse(unit);
    seen.computeIfAbsent(unit, key -> new HashSet<>()).add(analyzed);
    String file = SourceFiles.path(unit.getSourceFile());
    if (analyzed(unit) && !generated.containsKey(file)) {
      AddedTrees.Result found = AddedTrees.in(unit, parseOptions);
      generated.put(file, found.added());
      moves.put(unit, found.moves());
    }
  }

  private boolean analyzed(CompilationUnitTree unit) {
    Set<Tree> done = seen.getOrDefault(unit, Set.of());
    return done.contains(unit)
        || unit.getTypeDecls().stream()
            .filter(tree -> tree instanceof ClassTree)
            .allMatch(done::contains);
  }

  private final class Restorer implements TaskListener {
    @Override
    public void finished(TaskEvent event) {
      CompilationUnitTree unit = event.getCompilationUnit();
      if (event.getKind() == TaskEvent.Kind.ANALYZE && analyzed(unit)) {
        moves.getOrDefault(unit, List.of()).forEach(Move::undo);
        moves.remove(unit);
      }
    }

    @Override
    public void started(TaskEvent event) {
      if (event.getKind() == TaskEvent.Kind.GENERATE) {
        moves.values().forEach(made -> made.forEach(Move::undo));
        moves.clear();
      }
    }
  }
}
