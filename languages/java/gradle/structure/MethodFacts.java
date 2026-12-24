package nitpicker.structure;

import com.sun.source.tree.AnnotatedTypeTree;
import com.sun.source.tree.ArrayTypeTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.ExpressionStatementTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.ParameterizedTypeTree;
import com.sun.source.tree.StatementTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.TypeParameterTree;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import javax.lang.model.element.Modifier;
import nitpicker.structure.signature.BoundParameters;

final class MethodFacts {
  private static final String CONSTRUCTOR = "<init>";

  private MethodFacts() {}

  static String name(MethodTree tree, String owner) {
    return tree.getName().contentEquals(CONSTRUCTOR)
        ? owner.substring(owner.lastIndexOf('.') + 1)
        : tree.getName().toString();
  }

  static String signature(String qualifiedName, MethodTree tree) {
    return tree.getParameters().stream()
        .map(parameter -> parameter.getType().toString())
        .collect(Collectors.joining(", ", qualifiedName + "(", ")"));
  }

  static String json(
      MethodTree tree, Map<String, TypeParameterTree> variables, CompilationUnitTree unit) {
    String types =
        tree.getParameters().stream()
            .map(parameter -> Json.quote(erasedName(parameter.getType(), variables)))
            .collect(Collectors.joining(",", "[", "]"));
    return "\"parameterTypes\":"
        + types
        + (tree.getBody() == null ? ",\"declaration\":true" : "")
        + (isPrivateEmptyConstructor(tree) ? ",\"privateEmptyConstructor\":true" : "")
        + (isOverride(tree) ? ",\"override\":true" : "")
        + (BoundParameters.allBound(tree, unit) ? ",\"boundParameters\":true" : "");
  }

  private static String erasedName(Tree type, Map<String, TypeParameterTree> variables) {
    Map<String, TypeParameterTree> unresolved = new HashMap<>(variables);
    StringBuilder dimensions = new StringBuilder();
    Tree erased = type;
    Tree inner = inner(erased, unresolved);
    while (!inner.equals(erased)) {
      dimensions.append(erased instanceof ArrayTypeTree ? "[]" : "");
      erased = inner;
      inner = inner(erased, unresolved);
    }
    String name =
        switch (erased) {
          case TypeParameterTree unbounded -> "Object";
          case MemberSelectTree select -> select.getIdentifier().toString();
          default -> erased.toString();
        };
    return name + dimensions;
  }

  private static Tree inner(Tree type, Map<String, TypeParameterTree> unresolved) {
    return switch (type) {
      case ParameterizedTypeTree parameterized -> parameterized.getType();
      case ArrayTypeTree array -> array.getType();
      case AnnotatedTypeTree annotated -> annotated.getUnderlyingType();
      case IdentifierTree identifier -> {
        TypeParameterTree variable = unresolved.remove(identifier.getName().toString());
        yield variable == null ? identifier : bound(variable);
      }
      default -> type;
    };
  }

  private static Tree bound(TypeParameterTree variable) {
    return variable.getBounds().isEmpty() ? variable : variable.getBounds().get(0);
  }

  private static boolean isOverride(MethodTree tree) {
    return tree.getModifiers().getAnnotations().stream()
        .map(annotation -> annotation.getAnnotationType().toString())
        .anyMatch(name -> "Override".equals(name) || "java.lang.Override".equals(name));
  }

  private static boolean isPrivateEmptyConstructor(MethodTree tree) {
    if (tree.getBody() == null) {
      return false;
    }
    List<? extends StatementTree> statements = tree.getBody().getStatements();
    return tree.getName().contentEquals(CONSTRUCTOR)
        && tree.getModifiers().getFlags().contains(Modifier.PRIVATE)
        && tree.getParameters().isEmpty()
        && statements.stream().allMatch(MethodFacts::isSuperCall);
  }

  private static boolean isSuperCall(StatementTree statement) {
    return statement instanceof ExpressionStatementTree call
        && call.getExpression() instanceof MethodInvocationTree invocation
        && "super".equals(invocation.getMethodSelect().toString())
        && invocation.getArguments().isEmpty();
  }
}
