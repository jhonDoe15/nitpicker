package nitpicker.errorprone.generated;

import com.sun.source.tree.*;
import com.sun.source.util.*;
import java.io.*;
import java.util.*;
import javax.tools.*;
import nitpicker.errorprone.generated.positions.*;

final class AddedTrees extends TreePathScanner<Void, Boolean> {
  record Result(Added added, List<Move> moves) {}

  private final Set<String> written;
  private final PrimitiveIterator.OfInt free;
  private final Set<Long> places = new HashSet<>();
  private final Set<Long> writtenPlaces = new HashSet<>();
  private final Map<Long, Long> moved = new HashMap<>();
  private final List<Move> moves = new ArrayList<>();

  private AddedTrees(Set<String> written, PrimitiveIterator.OfInt free) {
    this.written = written;
    this.free = free;
  }

  static Result in(CompilationUnitTree unit, List<String> parseOptions) {
    try {
      CharSequence text = unit.getSourceFile().getCharContent(true);
      Set<String> written = writtenTrees(unit.getSourceFile(), parseOptions);
      AddedTrees trees = new AddedTrees(written, FreeOffsets.of(text));
      trees.scan(new TreePath(unit), false);
      return trees.result();
    } catch (IOException unreadable) {
      throw new UncheckedIOException(unreadable);
    }
  }

  private static Set<String> writtenTrees(JavaFileObject source, List<String> parseOptions)
      throws IOException {
    JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
    JavacTask plain =
        (JavacTask)
            compiler.getTask(null, null, diagnostic -> {}, parseOptions, null, List.of(source));
    Set<String> written = new HashSet<>();
    for (CompilationUnitTree parsed : plain.parse()) {
      new Keys(written).scan(parsed, null);
    }
    return written;
  }

  private Result result() {
    Map<Long, Boolean> shared = new HashMap<>();
    places.forEach(place -> shared.put(place, writtenPlaces.contains(place)));
    return new Result(new Added(shared, moved), moves);
  }

  @Override
  public Void scan(Tree tree, Boolean quiet) {
    if (tree == null) {
      return null;
    }
    notePlaces(tree, quiet);
    return super.scan(tree, quiet || Marks.suppressesAll(tree));
  }

  private void notePlaces(Tree tree, boolean quiet) {
    if (written.contains(TreePositions.key(tree))) {
      if (!(tree instanceof ModifiersTree || tree instanceof AnnotationTree)) {
        writtenPlaces.add(TreePositions.preferred(tree));
      }
    } else if (isGeneratedMember(tree) && free.hasNext() && move(tree)) {
      places.add(TreePositions.start(tree));
    } else if (!quiet) {
      addPlace(TreePositions.start(tree));
      addPlace(TreePositions.preferred(tree));
    }
  }

  private boolean isGeneratedMember(Tree tree) {
    return getCurrentPath().getLeaf() instanceof ClassTree
        && (Marks.suppressesAll(tree) || Marks.lombokGenerated(tree));
  }

  private boolean move(Tree member) {
    int at = free.nextInt();
    List<Move> made = Move.member(member, at, written);
    if (made.isEmpty()) {
      return false;
    }
    moved.put((long) at, (long) made.getFirst().from());
    moves.addAll(made);
    return true;
  }

  private void addPlace(long position) {
    if (position >= 0) {
      places.add(position);
    }
  }

  private static final class Keys extends TreeScanner<Void, Void> {
    private final Set<String> written;

    Keys(Set<String> written) {
      this.written = written;
    }

    @Override
    public Void scan(Tree tree, Void unused) {
      if (tree != null) {
        written.add(TreePositions.key(tree));
      }
      return super.scan(tree, null);
    }
  }
}
