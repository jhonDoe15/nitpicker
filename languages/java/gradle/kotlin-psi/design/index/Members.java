package nitpicker.kotlinpsi.design.index;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtParameter;

public final class Members {
  private final Hierarchy hierarchy;

  public Members(Hierarchy hierarchy) {
    this.hierarchy = hierarchy;
  }

  public @Nullable Prop prop(Owner owner, String name) {
    for (Owner level : hierarchy.ancestors(owner)) {
      Prop found = level.props.get(name);
      if (found != null) {
        return found;
      }
    }
    return null;
  }

  public boolean hasMember(Owner owner, String name) {
    return prop(owner, name) != null || !funs(owner, name).isEmpty();
  }

  public List<Fun> funs(Owner owner, String name) {
    Map<List<String>, Fun> bySignature = new LinkedHashMap<>();
    for (Owner level : hierarchy.ancestors(owner)) {
      for (Fun function : named(level, name)) {
        bySignature.putIfAbsent(signature(function), function);
      }
    }
    return new ArrayList<>(bySignature.values());
  }

  private static List<Fun> named(Owner owner, String name) {
    List<Fun> functions = new ArrayList<>();
    for (Fun function : owner.funs) {
      if (function.name.equals(name) && function.accessor == null && function.receiver == null) {
        functions.add(function);
      }
    }
    return functions;
  }

  public @Nullable Fun close(Owner owner) {
    for (Fun function : funs(owner, "close")) {
      if (function.params.isEmpty()) {
        return function;
      }
    }
    return null;
  }

  private static List<String> signature(Fun function) {
    List<String> types = new ArrayList<>();
    for (KtParameter parameter : function.params) {
      String type = Ps.typeText(parameter.getTypeReference(), "?");
      types.add(parameter.isVarArg() ? "*" + type : type);
    }
    return types;
  }
}
