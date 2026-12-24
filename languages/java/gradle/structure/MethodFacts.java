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
import com.sun.source.tree.VariableTree;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import javax.lang.model.element.Modifier;

final class MethodFacts {
  private static final String CONSTRUCTOR = "<init>";
  private static final Set<String> JAX_RS =
      Set.of("PathParam", "QueryParam", "HeaderParam", "FormParam", "CookieParam", "BeanParam");
  private static final Map<String, Set<String>> BINDING_ANNOTATIONS =
      Map.of(
          "org.springframework.web.bind.annotation",
          Set.of(
              "RequestParam",
              "RequestPart",
              "PathVariable",
              "RequestBody",
              "RequestHeader",
              "CookieValue",
              "MatrixVariable",
              "ModelAttribute"),
          "org.springframework.graphql.data.method.annotation",
          Set.of("Argument", "Arguments", "ContextValue", "LocalContextValue"),
          "com.netflix.graphql.dgs",
          Set.of("InputArgument"),
          "jakarta.ws.rs",
          JAX_RS,
          "javax.ws.rs",
          JAX_RS);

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
        + (isPrivateEmptyConstructor(tree) ? ",\"privateEmptyConstructor\":true" : "")
        + (isOverride(tree) ? ",\"override\":true" : "")
        + (hasOnlyBoundParameters(tree, unit) ? ",\"boundParameters\":true" : "");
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

  private static boolean hasOnlyBoundParameters(MethodTree tree, CompilationUnitTree unit) {
    if (tree.getParameters().isEmpty()) {
      return false;
    }
    Set<String> imports =
        unit.getImports().stream()
            .map(declaration -> declaration.getQualifiedIdentifier().toString())
            .collect(Collectors.toSet());
    return tree.getParameters().stream()
        .allMatch(parameter -> annotations(parameter).anyMatch(name -> isBinding(name, imports)));
  }

  private static Stream<String> annotations(VariableTree parameter) {
    return parameter.getModifiers().getAnnotations().stream()
        .map(annotation -> annotation.getAnnotationType().toString());
  }

  private static boolean isBinding(String written, Set<String> imports) {
    int dot = written.lastIndexOf('.');
    if (dot >= 0) {
      return BINDING_ANNOTATIONS
          .getOrDefault(written.substring(0, dot), Set.of())
          .contains(written.substring(dot + 1));
    }
    return BINDING_ANNOTATIONS.entrySet().stream()
        .filter(entry -> entry.getValue().contains(written))
        .map(Map.Entry::getKey)
        .anyMatch(folder -> imports.stream().anyMatch(name -> imports(name, folder, written)));
  }

  private static boolean imports(String imported, String folder, String name) {
    return imported.equals(folder + "." + name) || imported.equals(folder + ".*");
  }

  private static boolean isOverride(MethodTree tree) {
    return tree.getModifiers().getAnnotations().stream()
        .map(annotation -> annotation.getAnnotationType().toString())
        .anyMatch(name -> "Override".equals(name) || "java.lang.Override".equals(name));
  }

  private static boolean isPrivateEmptyConstructor(MethodTree tree) {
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
