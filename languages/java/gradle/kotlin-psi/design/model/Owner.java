package nitpicker.kotlinpsi.design.model;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.design.syntax.Modifiers;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.lexer.KtModifierKeywordToken;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtObjectDeclaration;

public final class Owner {
  public final String name;
  public final Source source;
  public final @Nullable KtClassOrObject psi;
  public final Map<String, Owner> nested = new LinkedHashMap<>();
  public final List<Fun> funs = new ArrayList<>();
  public final List<Fun> constructors = new ArrayList<>();
  public final Map<String, Prop> props = new LinkedHashMap<>();
  public final List<String> cases = new ArrayList<>();
  private final @Nullable Owner outer;
  private @Nullable Owner caseOf;

  public record Place(Source source, @Nullable Owner outer) {}

  public Owner(Place place, KtClassOrObject psi) {
    this.source = place.source();
    this.outer = place.outer();
    this.name = psi.getName();
    this.psi = psi;
    if (outer != null) {
      outer.nested.put(name, this);
    }
  }

  public Owner(Source source) {
    this.source = source;
    this.outer = null;
    this.name = source.stem;
    this.psi = null;
  }

  public boolean module() {
    return psi == null;
  }

  public boolean object() {
    return psi instanceof KtObjectDeclaration;
  }

  public boolean has(KtModifierKeywordToken modifier) {
    return psi instanceof KtClass type && type.hasModifier(modifier);
  }

  public String qname() {
    List<String> names = new ArrayList<>();
    for (Owner level = this; level != null; level = level.outer) {
      names.add(0, level.name);
    }
    return String.join(".", names);
  }

  public String id() {
    return module() ? source.path : source.path + "#" + qname();
  }

  public String fqn() {
    return source.pkg.isEmpty() ? qname() : source.pkg + "." + qname();
  }

  public boolean exported() {
    for (Owner level = this; level != null; level = level.outer) {
      if (level.psi != null && Modifiers.of(level.psi).hidden()) {
        return false;
      }
    }
    return true;
  }

  public @Nullable Owner companion() {
    Owner companion = null;
    for (Owner inner : nested.values()) {
      if (inner.psi instanceof KtObjectDeclaration object && object.isCompanion()) {
        companion = inner;
      }
    }
    return companion;
  }

  public @Nullable Owner instance() {
    return object() ? this : companion();
  }

  public boolean constructible() {
    return psi instanceof KtClass type && !type.isInterface() && !type.isEnum();
  }

  public @Nullable Owner caseOf() {
    return caseOf;
  }

  public boolean listed() {
    return caseOf == null;
  }

  public void listCases(List<Owner> subtypes) {
    cases.clear();
    for (Owner subtype : subtypes) {
      cases.add(subtype.name);
      subtype.caseOf = this;
    }
  }
}
