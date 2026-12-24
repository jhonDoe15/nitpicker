package nitpicker.kotlinpsi.design.lookup;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Predicate;
import nitpicker.kotlinpsi.design.index.Hierarchy;
import nitpicker.kotlinpsi.design.index.Index;
import nitpicker.kotlinpsi.design.index.TypeNames;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.design.model.Ty;
import nitpicker.kotlinpsi.syntax.Nullable;

public final class Functions {
  public record Site(String name, List<Arity.Arg> args, Source source) {}

  private final Index index;
  private final TypeNames names;
  private final Hierarchy hierarchy;

  public Functions(Index index, TypeNames names, Hierarchy hierarchy) {
    this.index = index;
    this.names = names;
    this.hierarchy = hierarchy;
  }

  public List<Fun> plain(String name, Source source) {
    return nearest(name, source, function -> function.receiver == null);
  }

  public @Nullable Fun extension(Ty receiver, Site site) {
    List<Fun> found =
        nearest(
            site.name(),
            site.source(),
            function ->
                receives(function, receiver) && Arity.bind(function.params, site.args()) != null);
    return found.size() == 1 ? found.get(0) : null;
  }

  private List<Fun> nearest(String name, Source source, Predicate<Fun> wanted) {
    for (List<Fun> tier : tiers(name, source)) {
      List<Fun> found =
          tier.stream().filter(function -> visible(function, source)).filter(wanted).toList();
      if (!found.isEmpty()) {
        return found;
      }
    }
    return List.of();
  }

  private List<List<Fun>> tiers(String name, Source source) {
    List<List<Fun>> tiers = new ArrayList<>();
    String imported = source.imports.get(name);
    if (imported != null) {
      int dot = imported.lastIndexOf('.');
      tiers.add(
          index.topFuns(dot < 0 ? "" : imported.substring(0, dot), imported.substring(dot + 1)));
    }
    tiers.add(index.topFuns(source.pkg, name));
    List<Fun> stars = new ArrayList<>();
    for (String prefix : source.stars) {
      stars.addAll(index.topFuns(prefix, name));
    }
    tiers.add(stars);
    return tiers;
  }

  private static boolean visible(Fun function, Source source) {
    return !function.modifiers.isPrivate() || function.owner.source == source;
  }

  private boolean receives(Fun function, Ty receiver) {
    Ty declared = names.resolve(function.receiver, function.owner.source);
    if (declared.owner != null && receiver.owner != null) {
      return hierarchy.subtype(receiver.owner, declared.owner);
    }
    return declared.text != null
        && receiver.text != null
        && Arity.withoutNull(declared.text).equals(Arity.withoutNull(receiver.text));
  }
}
