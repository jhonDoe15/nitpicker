package nitpicker.kotlinpsi.design.index;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.PsiFile;
import org.jetbrains.kotlin.psi.KtClassOrObject;

public final class Index {
  public final List<Source> sources;
  public final List<Owner> owners = new ArrayList<>();
  public final Map<PsiElement, Owner> byPsi = new HashMap<>();
  private final Map<String, Owner> types = new HashMap<>();
  private final Set<String> duplicated = new HashSet<>();
  private final Map<TopLevel, List<Fun>> functions = new HashMap<>();
  private final Map<TopLevel, List<Prop>> properties = new HashMap<>();
  private final Map<PsiFile, Source> files = new HashMap<>();
  private final Map<Source, Owner> modules = new HashMap<>();

  private record TopLevel(String pkg, String name) {}

  public Index(List<Source> sources) {
    this.sources = sources;
    for (Source source : sources) {
      files.put(source.psi, source);
    }
    new Declarer(this).run();
    Ids.assign(owners);
  }

  public Source sourceOf(PsiElement element) {
    return Objects.requireNonNull(files.get(element.getContainingFile()));
  }

  public @Nullable Owner type(String fqn) {
    return duplicated.contains(fqn) ? null : types.get(fqn);
  }

  void register(Owner owner, KtClassOrObject psi) {
    owners.add(owner);
    byPsi.put(psi, owner);
    if (types.put(owner.fqn(), owner) != null) {
      duplicated.add(owner.fqn());
    }
  }

  Owner module(Source source) {
    return modules.computeIfAbsent(
        source,
        key -> {
          Owner module = new Owner(key);
          owners.add(module);
          return module;
        });
  }

  void addTop(Source source, Fun function) {
    declarations(functions, source, function.name).add(function);
  }

  void addTop(Source source, Prop prop) {
    declarations(properties, source, prop.name).add(prop);
  }

  private static <T> List<T> declarations(Map<TopLevel, List<T>> all, Source source, String name) {
    return all.computeIfAbsent(new TopLevel(source.pkg, name), key -> new ArrayList<>());
  }

  public List<Fun> topFuns(String pkg, String name) {
    return functions.getOrDefault(new TopLevel(pkg, name), List.of());
  }

  public List<Prop> topProps(String pkg, String name) {
    return properties.getOrDefault(new TopLevel(pkg, name), List.of());
  }
}
