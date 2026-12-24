package nitpicker.designfacts.model;

import com.sun.source.tree.ClassTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.NewClassTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.VariableTree;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import javax.lang.model.element.Modifier;
import nitpicker.designfacts.syntax.Names;
import nitpicker.designfacts.syntax.Nullable;

public final class TypeInfo {
  public record Name(String simple, String qualified, String fqn, Set<String> typeVars) {
    private static Name of(ClassTree tree, Unit unit, @Nullable TypeInfo outer) {
      String simple = tree.getSimpleName().toString();
      String qualified = outer == null ? simple : outer.name.qualified + "." + simple;
      String fqn = outer == null ? Names.qualify(unit.pkg, simple) : outer.name.fqn + "." + simple;
      return new Name(simple, qualified, fqn, Names.typeVars(tree.getTypeParameters()));
    }
  }

  public record Lombok(
      boolean data, boolean privateFields, boolean finalFields, boolean replaceable) {
    private static final Lombok NONE = new Lombok(false, false, false, false);
  }

  public final Unit unit;
  public final ClassTree tree;
  public final @Nullable TypeInfo outer;
  public final Name name;
  public final Relations relations = new Relations();
  public final List<FieldInfo> fields = new ArrayList<>();
  public final List<String> cases = new ArrayList<>();
  public final List<MethodInfo> methods = new ArrayList<>();
  private Lombok lombok = Lombok.NONE;
  private @Nullable String designKind;

  public TypeInfo(Unit unit, ClassTree tree, @Nullable TypeInfo outer) {
    this.unit = unit;
    this.tree = tree;
    this.outer = outer;
    this.name = Name.of(tree, unit, outer);
    readMembers();
  }

  public String id() {
    return unit.file + "#" + name.qualified;
  }

  public Set<String> typeVars() {
    return name.typeVars;
  }

  public Lombok lombok() {
    return lombok;
  }

  public void annotate(Lombok traits) {
    this.lombok = traits;
  }

  public @Nullable String designKind() {
    return designKind;
  }

  public void classify(String kind) {
    this.designKind = kind;
  }

  public boolean isShaped() {
    return "class".equals(designKind) || "data".equals(designKind);
  }

  public boolean isAsked() {
    return isShaped() || "interface".equals(designKind);
  }

  private void readMembers() {
    List<MethodInfo.Param> components = new ArrayList<>();
    for (Tree member : tree.getMembers()) {
      if (member instanceof VariableTree variable) {
        readField(variable, components);
      }
    }
    for (Tree member : tree.getMembers()) {
      if (member instanceof MethodTree method) {
        methods.add(readMethod(method, components));
      }
    }
  }

  private void readField(VariableTree variable, List<MethodInfo.Param> components) {
    if (isEnum()
        && variable.getInitializer() instanceof NewClassTree
        && variable.getType().toString().equals(name.simple)) {
      cases.add(variable.getName().toString());
      return;
    }
    boolean isStatic =
        variable.getModifiers().getFlags().contains(Modifier.STATIC) || isInterface();
    fields.add(new FieldInfo(this, variable, isStatic));
    if (isRecord() && !isStatic) {
      components.add(
          new MethodInfo.Param(variable.getName().toString(), variable.getType(), false));
    }
  }

  private MethodInfo readMethod(MethodTree method, List<MethodInfo.Param> components) {
    List<MethodInfo.Param> params = new ArrayList<>();
    for (VariableTree parameter : method.getParameters()) {
      String name = parameter.getName().toString();
      params.add(new MethodInfo.Param(name, parameter.getType(), unit.isVarargs(parameter)));
    }
    MethodInfo info = new MethodInfo(this, method, params);
    boolean bare = info.isConstructor() && params.isEmpty() && !components.isEmpty();
    boolean compact = isRecord() && bare && !Names.delegates(method);
    return compact ? new MethodInfo(this, method, List.copyOf(components)) : info;
  }

  public Tree.Kind kind() {
    return tree.getKind();
  }

  public boolean isInterface() {
    return kind() == Tree.Kind.INTERFACE || kind() == Tree.Kind.ANNOTATION_TYPE;
  }

  public boolean isEnum() {
    return kind() == Tree.Kind.ENUM;
  }

  public boolean isRecord() {
    return kind() == Tree.Kind.RECORD;
  }

  public Set<Modifier> flags() {
    return tree.getModifiers().getFlags();
  }

  public @Nullable FieldInfo field(String wanted) {
    for (FieldInfo field : fields) {
      if (field.name.equals(wanted)) {
        return field;
      }
    }
    return null;
  }

  public boolean declaresGetter(String wanted) {
    for (MethodInfo method : methods) {
      if (method.name.equals(wanted) && method.params.isEmpty()) {
        return true;
      }
    }
    return false;
  }

  public boolean definesEquality() {
    return lombok.data
        || Names.hasAnnotation(tree.getModifiers(), "EqualsAndHashCode")
        || methods.stream().anyMatch(MethodInfo::isEquals);
  }

  public boolean exported() {
    TypeInfo inner = this;
    while (inner.outer != null) {
      if (!(inner.flags().contains(Modifier.PUBLIC) || inner.outer.isInterface())) {
        return false;
      }
      inner = inner.outer;
    }
    return inner.flags().contains(Modifier.PUBLIC);
  }
}
