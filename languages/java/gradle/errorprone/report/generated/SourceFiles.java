package nitpicker.errorprone.generated;

import com.sun.source.util.TaskEvent;
import com.sun.source.util.TreePath;
import com.sun.source.util.Trees;
import java.nio.file.Path;
import java.util.Optional;
import javax.tools.JavaFileObject;

public final class SourceFiles {
  private SourceFiles() {}

  public static boolean isFile(JavaFileObject source) {
    return "file".equalsIgnoreCase(source.toUri().getScheme());
  }

  public static Optional<TreePath> declaration(TaskEvent event, Trees trees) {
    return Optional.ofNullable(event.getTypeElement()).map(trees::getPath);
  }

  public static String path(JavaFileObject source) {
    return isFile(source) ? Path.of(source.toUri()).toString() : source.toUri().toString();
  }
}
