package nitpicker.designfacts.facts;

import com.sun.source.tree.AnnotationTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.ModifiersTree;
import com.sun.source.tree.Tree;
import java.util.List;
import java.util.Set;
import javax.lang.model.element.Modifier;
import nitpicker.designfacts.model.MethodInfo;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.resolve.Lookup;
import nitpicker.designfacts.resolve.Project;
import nitpicker.designfacts.scope.Site;
import nitpicker.designfacts.syntax.Names;

public final class Surface {
  private static final Set<String> QUIET =
      Set.of(
          "Override",
          "SuppressWarnings",
          "Deprecated",
          "SafeVarargs",
          "FunctionalInterface",
          "Nullable",
          "NonNull",
          "Nonnull",
          "NotNull",
          "CheckForNull",
          "VisibleForTesting",
          "CanIgnoreReturnValue",
          "CheckReturnValue",
          "Contract",
          "Generated",
          "Immutable",
          "ThreadSafe",
          "NotThreadSafe",
          "Beta");
  private static final Set<String> LOMBOK =
      Set.of(
          "Getter",
          "Setter",
          "Data",
          "Value",
          "Builder",
          "ToString",
          "EqualsAndHashCode",
          "NoArgsConstructor",
          "AllArgsConstructor",
          "RequiredArgsConstructor",
          "Slf4j",
          "Log",
          "Log4j2",
          "CommonsLog",
          "Accessors",
          "FieldDefaults",
          "With",
          "Singular",
          "Cleanup",
          "SneakyThrows",
          "Synchronized",
          "Jacksonized",
          "Delegate",
          "Generated");
  private static final List<String> QUIET_PACKAGES =
      List.of(
          "lombok.",
          "java.lang.",
          "org.jetbrains.annotations.",
          "org.checkerframework.",
          "org.jspecify.",
          "com.google.errorprone.annotations.",
          "javax.annotation.Nonnull",
          "javax.annotation.Nullable",
          "javax.annotation.CheckForNull",
          "jakarta.annotation.Nonnull",
          "jakarta.annotation.Nullable",
          "edu.umd.cs.findbugs.annotations.",
          "java.lang.annotation.");

  private final Project project;
  private final Lookup lookup;

  public Surface(Project project, Lookup lookup) {
    this.project = project;
    this.lookup = lookup;
  }

  public boolean exported(MethodInfo method) {
    if (!method.owner.exported()) {
      return false;
    }
    boolean visible = method.flags.contains(Modifier.PUBLIC);
    return visible || (method.owner.isInterface() && !method.flags.contains(Modifier.PRIVATE));
  }

  public boolean packaged(MethodInfo method) {
    if (exported(method) || method.flags.contains(Modifier.PRIVATE)) {
      return false;
    }
    TypeInfo owner = method.owner;
    while (owner != null && !owner.flags().contains(Modifier.PRIVATE)) {
      owner = owner.outer;
    }
    return owner == null;
  }

  public boolean entry(MethodInfo method) {
    MethodTree tree = method.tree;
    if (tree == null) {
      return false;
    }
    if (started(method, tree.getModifiers())) {
      return true;
    }
    if (method.isConstructor() || method.isStatic() || objectMethod(method)) {
      return false;
    }
    return Names.hasAnnotation(tree.getModifiers(), "Override")
        || !lookup.overridden(method).isEmpty();
  }

  private boolean started(MethodInfo method, ModifiersTree modifiers) {
    TypeInfo owner = method.owner;
    return frameworkAnnotated(modifiers, owner)
        || isMain(method)
        || (method.isConstructor() && frameworkAnnotated(owner.tree.getModifiers(), owner));
  }

  private static boolean objectMethod(MethodInfo method) {
    return method.isEquals()
        || (method.params.isEmpty() && Set.of("toString", "hashCode").contains(method.name));
  }

  public static boolean isMain(MethodInfo method) {
    return "main".equals(method.name)
        && method.isStatic()
        && method.flags.contains(Modifier.PUBLIC)
        && method.returnsVoid()
        && launchable(method.params);
  }

  private static boolean launchable(List<MethodInfo.Param> params) {
    return params.isEmpty()
        || (params.size() == 1 && "String[]".equals(Names.typeText(params.get(0).type())));
  }

  private boolean frameworkAnnotated(ModifiersTree modifiers, TypeInfo owner) {
    for (AnnotationTree annotation : modifiers.getAnnotations()) {
      if (framework(annotation, owner)) {
        return true;
      }
    }
    return false;
  }

  private boolean declared(Tree type, TypeInfo owner) {
    return project.resolveTree(type, new Site(owner.outer, owner.unit, Set.of())) != null
        || project.resolveTree(type, new Site(owner, owner.unit, Set.of())) != null;
  }

  private boolean framework(AnnotationTree annotation, TypeInfo owner) {
    List<String> parts = Names.segments(annotation.getAnnotationType());
    String simple = parts.get(parts.size() - 1);
    if (QUIET.contains(simple) || declared(annotation.getAnnotationType(), owner)) {
      return false;
    }
    if (owner.unit.lombok && (LOMBOK.contains(parts.get(0)) || LOMBOK.contains(simple))) {
      return false;
    }
    String name = parts.size() > 1 ? String.join(".", parts) : owner.unit.single.get(simple);
    return name == null || QUIET_PACKAGES.stream().noneMatch(name::startsWith);
  }
}
