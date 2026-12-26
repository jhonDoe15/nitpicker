package nitpicker.kotlinpsi.design.collect;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Kinds;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtParameter;

public final class Uses {
  public static final class Use {
    private final Set<String> fields = new LinkedHashSet<>();
    private final List<Object> forwards = new ArrayList<>();
    private boolean opaque;

    public void hide() {
      opaque = true;
    }

    public void field(String name) {
      fields.add(name);
    }

    public void forward(Fun target, int position) {
      forwards.add(m("target", target.id(), "position", position));
    }
  }

  private final Map<Integer, Use> byParameter = new LinkedHashMap<>();

  public Uses(Ctx ctx, Fun function) {
    for (int i = 0; i < function.params.size(); i++) {
      KtParameter parameter = function.params.get(i);
      Owner type = ctx.names.resolve(parameter.getTypeReference(), function.owner.source).owner;
      if (type != null && type.listed() && Kinds.usable(type) && !parameter.isVarArg()) {
        byParameter.put(i, new Use());
      }
    }
  }

  public @Nullable Use of(int parameter) {
    return byParameter.get(parameter);
  }

  public List<Object> facts() {
    List<Object> facts = new ArrayList<>();
    byParameter.forEach(
        (parameter, use) ->
            facts.add(
                m(
                    "param",
                    parameter,
                    "fields",
                    new ArrayList<>(use.fields),
                    "forwards",
                    use.forwards,
                    "opaque",
                    use.opaque ? Boolean.TRUE : null)));
    return facts;
  }
}
