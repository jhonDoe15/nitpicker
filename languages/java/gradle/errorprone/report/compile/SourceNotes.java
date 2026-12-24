package nitpicker.errorprone.compile;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.stream.IntStream;
import javax.tools.Diagnostic;
import javax.tools.JavaFileObject;

record SourceNotes(
    boolean statementEnds,
    Map<String, List<ClassSpan>> classes,
    Map<String, Map<Long, Long>> ends,
    Map<String, int[]> lineStarts) {
  record ClassSpan(long start, long end, List<String> annotations) {}

  SourceNotes(boolean statementEnds) {
    this(statementEnds, new TreeMap<>(), new HashMap<>(), new HashMap<>());
  }

  void addClass(String file, ClassSpan span) {
    classes.computeIfAbsent(file, name -> new ArrayList<>()).add(span);
  }

  void addStatement(String file, long start, long end) {
    ends.computeIfAbsent(file, name -> new HashMap<>()).merge(start, end, Math::max);
  }

  List<String> annotationsAt(String file, long position) {
    return classes.getOrDefault(file, List.of()).stream()
        .filter(span -> span.start() <= position && position < span.end())
        .sorted(Comparator.comparingLong(ClassSpan::start).reversed())
        .flatMap(span -> span.annotations().stream())
        .distinct()
        .toList();
  }

  long endOf(String file, Diagnostic<?> diagnostic) {
    return ends.getOrDefault(file, Map.of())
        .getOrDefault(diagnostic.getStartPosition(), diagnostic.getEndPosition());
  }

  long lineAt(JavaFileObject source, long position) {
    int[] starts =
        lineStarts.computeIfAbsent(source.toUri().toString(), name -> lineStarts(source));
    int index = Arrays.binarySearch(starts, (int) Math.min(Integer.MAX_VALUE, position));
    return index >= 0 ? index + 1L : -index - 1L;
  }

  private static int[] lineStarts(JavaFileObject source) {
    try {
      String text = source.getCharContent(true).toString();
      return IntStream.concat(
              IntStream.of(0),
              IntStream.range(1, text.length() + 1).filter(at -> text.charAt(at - 1) == '\n'))
          .toArray();
    } catch (IOException unreadable) {
      throw new UncheckedIOException(unreadable);
    }
  }
}
