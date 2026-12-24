package nitpicker.errorprone.generated.positions;

import com.sun.source.tree.AnnotationTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.VariableTree;
import java.util.List;

public final class Marks {
  private Marks() {}

  public static boolean suppressesAll(Tree tree) {
    return annotations(tree).stream()
        .map(Object::toString)
        .anyMatch(text -> text.contains("SuppressWarnings") && text.contains("\"all\""));
  }

  public static boolean lombokGenerated(Tree tree) {
    return annotations(tree).stream()
        .map(Object::toString)
        .anyMatch(text -> text.startsWith("@lombok.Generated"));
  }

  private static List<? extends AnnotationTree> annotations(Tree tree) {
    return switch (tree) {
      case ClassTree type -> type.getModifiers().getAnnotations();
      case MethodTree method -> method.getModifiers().getAnnotations();
      case VariableTree variable -> variable.getModifiers().getAnnotations();
      default -> List.of();
    };
  }
}
