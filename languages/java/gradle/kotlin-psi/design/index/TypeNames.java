package nitpicker.kotlinpsi.design.index;

import java.util.ArrayList;
import java.util.List;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.design.model.Ty;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtTypeParameter;
import org.jetbrains.kotlin.psi.KtTypeParameterListOwner;
import org.jetbrains.kotlin.psi.KtTypeReference;
import org.jetbrains.kotlin.psi.KtUserType;

public final class TypeNames {
  private final Index index;

  public TypeNames(Index index) {
    this.index = index;
  }

  public Ty resolve(@Nullable KtTypeReference reference, Source source) {
    if (reference == null) {
      return Ty.UNKNOWN;
    }
    Owner owner =
        Ps.typeElement(reference) instanceof KtUserType type
            ? owner(type, reference, source)
            : null;
    return owner == null ? Ty.text(Ps.typeText(reference)) : Ty.of(owner);
  }

  private @Nullable Owner owner(KtUserType type, KtTypeReference reference, Source source) {
    List<String> parts = new ArrayList<>();
    for (KtUserType part = type; part != null; part = part.getQualifier()) {
      parts.add(0, part.getReferencedName());
    }
    boolean parameter = parts.size() == 1 && typeParameter(parts.get(0), reference);
    return parameter ? null : chain(parts, reference, source);
  }

  public @Nullable Owner chain(List<String> parts, PsiElement at, Source source) {
    Owner current = lookup(parts.get(0), at, source);
    if (current == null) {
      return parts.size() > 1 ? index.type(String.join(".", parts)) : null;
    }
    for (String part : parts.subList(1, parts.size())) {
      current = current.nested.get(part);
      if (current == null) {
        return null;
      }
    }
    return current;
  }

  public @Nullable Owner lookup(String name, PsiElement at, Source source) {
    for (PsiElement p = at; p != null; p = p.getParent()) {
      Owner enclosing = index.byPsi.get(p);
      Owner found = enclosing == null ? null : visibleIn(enclosing, name);
      if (found != null) {
        return found;
      }
    }
    return imported(name, source);
  }

  private static @Nullable Owner visibleIn(Owner enclosing, String name) {
    return enclosing.name.equals(name) ? enclosing : enclosing.nested.get(name);
  }

  private @Nullable Owner imported(String name, Source source) {
    String imported = source.imports.get(name);
    if (imported != null) {
      return index.type(imported);
    }
    Owner samePackage = index.type(source.pkg.isEmpty() ? name : source.pkg + "." + name);
    return samePackage == null ? starred(name, source) : samePackage;
  }

  private @Nullable Owner starred(String name, Source source) {
    Owner found = null;
    for (String star : source.stars) {
      Owner candidate = index.type(star + "." + name);
      if (candidate != null && found != null && found != candidate) {
        return null;
      }
      found = candidate != null ? candidate : found;
    }
    return found;
  }

  private static boolean typeParameter(String name, PsiElement at) {
    for (PsiElement p = at; p != null; p = p.getParent()) {
      if (p instanceof KtTypeParameterListOwner owner && declares(owner, name)) {
        return true;
      }
    }
    return false;
  }

  private static boolean declares(KtTypeParameterListOwner owner, String name) {
    for (KtTypeParameter parameter : owner.getTypeParameters()) {
      if (name.equals(parameter.getName())) {
        return true;
      }
    }
    return false;
  }
}
