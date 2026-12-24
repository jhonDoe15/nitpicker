package nitpicker.designfacts.scope;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;
import nitpicker.designfacts.model.MethodInfo;
import nitpicker.designfacts.model.Ty;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.model.Unit;
import nitpicker.designfacts.syntax.Nullable;

public final class Ctx {
  public final TypeInfo owner;
  public final Unit unit;
  public final Set<String> typeVars;
  public final @Nullable MethodInfo method;
  public final Nesting nesting = new Nesting();
  private int classDepth;
  private final Deque<Map<String, Local>> scopes = new ArrayDeque<>();
  private final Map<String, Integer> declarations = new HashMap<>();

  private Ctx(TypeInfo owner, Set<String> typeVars, @Nullable MethodInfo method) {
    this.owner = owner;
    this.unit = owner.unit;
    this.typeVars = typeVars;
    this.method = method;
    this.scopes.push(new HashMap<>());
  }

  public Site site() {
    return new Site(owner, unit, typeVars);
  }

  public static Ctx forMethod(MethodInfo method) {
    return new Ctx(method.owner, method.typeVars(), method);
  }

  public static Ctx forSignature(MethodInfo method) {
    return new Ctx(method.owner, method.typeVars(), null);
  }

  public static Ctx forType(TypeInfo owner) {
    return new Ctx(owner, Set.of(), null);
  }

  public void push() {
    scopes.push(new HashMap<>());
  }

  public void pop() {
    scopes.pop();
  }

  public void enterClass() {
    classDepth++;
  }

  public void leaveClass() {
    classDepth--;
  }

  public boolean insideClass() {
    return classDepth > 0;
  }

  public @Nullable Local lookup(String name) {
    for (Map<String, Local> scope : scopes) {
      Local found = scope.get(name);
      if (found != null) {
        return found;
      }
    }
    return null;
  }

  public void declareParameter(String name, Ty ty, int param) {
    add(name, ty, new Local.Origin(param, classDepth));
  }

  public void declare(String name, Ty ty) {
    Local existing = lookup(name);
    if (existing != null && existing.origin.classDepth() == classDepth) {
      existing.forgetType();
    } else {
      add(name, ty, new Local.Origin(-1, classDepth));
    }
  }

  private void add(String name, Ty ty, Local.Origin origin) {
    int ordinal = declarations.merge(name, 1, Integer::sum);
    Local local = new Local(ordinal == 1 ? name : name + "#" + ordinal, ty, origin);
    scopes.getFirst().put(name, local);
  }
}
