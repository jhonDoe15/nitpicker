package nitpicker.structure.signature;

import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.VariableTree;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public final class BoundParameters {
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
          "org.springframework.data.repository.query",
          Set.of("Param"),
          "com.netflix.graphql.dgs",
          Set.of("InputArgument"),
          "jakarta.ws.rs",
          JAX_RS,
          "javax.ws.rs",
          JAX_RS,
          "feign",
          Set.of("Param", "HeaderMap", "QueryMap"),
          "org.apache.ibatis.annotations",
          Set.of("Param"),
          "retrofit2.http",
          Set.of(
              "Body",
              "Field",
              "FieldMap",
              "Header",
              "HeaderMap",
              "Part",
              "PartMap",
              "Path",
              "Query",
              "QueryMap",
              "QueryName",
              "Tag",
              "Url"));

  private BoundParameters() {}

  public static boolean allBound(MethodTree tree, CompilationUnitTree unit) {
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
}
