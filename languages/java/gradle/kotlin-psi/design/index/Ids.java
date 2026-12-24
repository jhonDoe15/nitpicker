package nitpicker.kotlinpsi.design.index;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.syntax.Ps;
import org.jetbrains.kotlin.psi.KtParameter;

final class Ids {
  private Ids() {}

  static void assign(List<Owner> owners) {
    Set<String> used = new HashSet<>();
    for (Owner owner : owners) {
      assign(owner, used);
    }
  }

  private static void assign(Owner owner, Set<String> used) {
    List<Fun> all = new ArrayList<>(owner.funs);
    all.addAll(owner.constructors);
    Map<String, List<Fun>> groups = new LinkedHashMap<>();
    for (Fun function : all) {
      groups.computeIfAbsent(base(owner, function), key -> new ArrayList<>()).add(function);
    }
    groups.forEach(
        (name, group) -> {
          for (Fun function : group) {
            String id = group.size() == 1 ? name : name + "(" + signature(function) + ")";
            function.identify(unique(id, used));
          }
        });
  }

  private static String base(Owner owner, Fun function) {
    String prefix = owner.source.path + "#" + (owner.module() ? "" : owner.qname() + ".");
    if (function.constructor()) {
      return prefix + "<init>";
    }
    String receiver = function.receiver == null ? "" : "@" + Ps.typeText(function.receiver);
    return prefix + function.name + receiver + (function.accessor == null ? "" : ":get");
  }

  private static String signature(Fun function) {
    List<String> types = new ArrayList<>();
    for (KtParameter parameter : function.params) {
      types.add(Ps.typeText(parameter.getTypeReference(), "?"));
    }
    return String.join(",", types);
  }

  private static String unique(String id, Set<String> used) {
    String candidate = id;
    for (int n = 2; !used.add(candidate); n++) {
      candidate = id + "~" + n;
    }
    return candidate;
  }
}
