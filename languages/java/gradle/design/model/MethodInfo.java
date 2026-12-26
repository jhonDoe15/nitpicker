package nitpicker.designfacts.model;

import com.sun.source.tree.BlockTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.Tree;
import java.util.List;
import java.util.Set;
import javax.lang.model.element.Modifier;
import nitpicker.designfacts.syntax.Names;
import nitpicker.designfacts.syntax.Nullable;

public final class MethodInfo {
  public record Param(String name, Tree type, boolean varargs) {}

  public record Getter(String name, Tree returnType, String field, Set<Modifier> flags, int line) {}

  public final TypeInfo owner;
  public final @Nullable MethodTree tree;
  public final String name;
  public final List<Param> params;
  public final @Nullable Tree returnType;
  public final Set<Modifier> flags;
  public final int line;
  private final Set<String> typeVars;
  private String id = "";
  private @Nullable String accessorField;

  public MethodInfo(TypeInfo owner, MethodTree tree, List<Param> params) {
    this.owner = owner;
    this.tree = tree;
    this.name = tree.getName().toString();
    this.flags = tree.getModifiers().getFlags();
    this.params = params;
    this.returnType = tree.getReturnType();
    this.line = owner.unit.line(tree);
    this.typeVars = Names.typeVars(tree.getTypeParameters());
  }

  public MethodInfo(TypeInfo owner, Getter getter) {
    this.owner = owner;
    this.tree = null;
    this.name = getter.name();
    this.params = List.of();
    this.returnType = getter.returnType();
    this.flags = getter.flags();
    this.accessorField = getter.field();
    this.line = getter.line();
    this.typeVars = Set.of();
  }

  public Set<String> typeVars() {
    return typeVars;
  }

  public String id() {
    return id;
  }

  public void identify(String chosen) {
    this.id = chosen;
  }

  public @Nullable String accessorField() {
    return accessorField;
  }

  public void markAccessor(String field) {
    this.accessorField = field;
  }

  public String kind() {
    if (isConstructor()) {
      return "constructor";
    }
    return accessorField() != null ? "accessor" : "method";
  }

  public boolean isConstructor() {
    return "<init>".equals(name);
  }

  public boolean isStatic() {
    return flags.contains(Modifier.STATIC);
  }

  public @Nullable BlockTree body() {
    return tree == null ? null : tree.getBody();
  }

  public boolean returnsVoid() {
    return "void".equals(String.valueOf(returnType));
  }

  public boolean isVarargs() {
    return !params.isEmpty() && params.get(params.size() - 1).varargs();
  }

  public int fixedCount() {
    return params.size() - (isVarargs() ? 1 : 0);
  }

  public boolean accepts(int argc) {
    return params.size() == argc || (isVarargs() && argc >= params.size() - 1);
  }

  public boolean isEquals() {
    return "equals".equals(name) && !isStatic() && params.size() == 1;
  }

  public String displayName() {
    return isConstructor() ? owner.name.simple() : name;
  }

  public boolean matchesParams(MethodInfo method) {
    for (int index = 0; index < params.size(); index++) {
      String written = Names.typeText(params.get(index).type());
      if (!matchesParam(written, Names.typeText(method.params.get(index).type()))) {
        return false;
      }
    }
    return true;
  }

  private boolean matchesParam(String written, String given) {
    String base = written.replace("[]", "");
    if (typeVars.contains(base) || owner.typeVars().contains(base)) {
      return given.endsWith(written.substring(base.length()));
    }
    return simpleName(written).equals(simpleName(given));
  }

  private static String simpleName(String written) {
    return written.substring(written.lastIndexOf('.') + 1);
  }
}
