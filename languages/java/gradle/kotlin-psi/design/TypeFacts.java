package nitpicker.kotlinpsi.design;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;
import nitpicker.kotlinpsi.design.judge.Owned;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Kinds;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;

final class TypeFacts {
  private final Ctx ctx;
  private final Owner owner;
  private final String kind;

  private TypeFacts(Ctx ctx, Owner owner) {
    this.ctx = ctx;
    this.owner = owner;
    this.kind = Kinds.of(owner);
  }

  static List<Map<String, Object>> build(Ctx ctx) {
    List<Map<String, Object>> types = new ArrayList<>();
    for (Owner owner : ctx.index.owners) {
      if (owner.listed()) {
        types.add(new TypeFacts(ctx, owner).facts());
      }
    }
    return types;
  }

  private Map<String, Object> facts() {
    boolean exported = owner.exported();
    return m(
        "id",
        owner.id(),
        "file",
        owner.source.path,
        "name",
        owner.name,
        "line",
        owner.source.line(place()),
        "kind",
        kind,
        "exported",
        exported,
        "published",
        (ctx.library && exported) ? Boolean.TRUE : null,
        "fields",
        fields(),
        "cases",
        "enum".equals(kind) ? new ArrayList<>(owner.cases) : null,
        "supertypes",
        supertypes(),
        "references",
        owner.module() ? ids(ctx.references.initializers(owner)) : null);
  }

  private @Nullable List<Object> supertypes() {
    Set<Object> ids = new LinkedHashSet<>();
    for (Owner parent : ctx.hierarchy.supers(owner)) {
      if (parent.listed() && parent != owner) {
        ids.add(parent.id());
      }
    }
    return Missing.nonEmpty(new ArrayList<>(ids));
  }

  private static @Nullable List<Object> ids(Iterable<Fun> functions) {
    List<Object> ids = new ArrayList<>();
    functions.forEach(function -> ids.add(function.id()));
    return Missing.nonEmpty(ids);
  }

  private PsiElement place() {
    if (owner.psi != null) {
      PsiElement name = owner.psi.getNameIdentifier();
      return name == null ? owner.psi : name;
    }
    Stream<PsiElement> functions = owner.funs.stream().map(function -> function.psi);
    Stream<PsiElement> properties = owner.props.values().stream().map(prop -> prop.psi);
    return Stream.concat(functions, properties)
        .min(Comparator.comparingInt(PsiElement::getTextOffset))
        .orElseThrow();
  }

  private @Nullable List<Object> fields() {
    if ("interface".equals(kind)) {
      return null;
    }
    List<Object> fields = new ArrayList<>();
    for (Prop prop : owner.props.values()) {
      if (prop.field || "data".equals(kind)) {
        fields.add(
            m(
                "name",
                prop.name,
                "mutable",
                Owned.mutable(ctx, prop) ? Boolean.TRUE : null,
                "private",
                prop.modifiers.hidden() ? Boolean.TRUE : null));
      }
    }
    return Missing.nonEmpty(fields);
  }
}
