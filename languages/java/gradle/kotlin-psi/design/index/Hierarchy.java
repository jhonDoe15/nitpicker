package nitpicker.kotlinpsi.design.index;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Ty;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtObjectDeclaration;
import org.jetbrains.kotlin.psi.KtSuperTypeListEntry;

public final class Hierarchy {
  private final TypeNames names;
  private final Map<Owner, Supertypes> supertypes = new HashMap<>();
  private final Map<Owner, Set<Owner>> chains = new HashMap<>();

  private record Supertypes(List<Owner> project, boolean external) {}

  public Hierarchy(TypeNames names, Index index) {
    this.names = names;
    link(index);
  }

  public List<Owner> supers(Owner owner) {
    return supertypesOf(owner).project();
  }

  public boolean external(Owner owner) {
    return supertypesOf(owner).external();
  }

  private Supertypes supertypesOf(Owner owner) {
    return supertypes.computeIfAbsent(owner, this::resolve);
  }

  public Set<Owner> ancestors(Owner owner) {
    return chains.computeIfAbsent(owner, this::chain);
  }

  private Set<Owner> chain(Owner owner) {
    Set<Owner> seen = new LinkedHashSet<>();
    Deque<Owner> queue = new ArrayDeque<>(List.of(owner));
    while (!queue.isEmpty()) {
      Owner next = queue.remove();
      if (seen.add(next)) {
        queue.addAll(supers(next));
      }
    }
    return seen;
  }

  public boolean subtype(Owner sub, Owner sup) {
    return ancestors(sub).contains(sup);
  }

  private Supertypes resolve(Owner owner) {
    List<Owner> project = new ArrayList<>();
    boolean outside = false;
    List<KtSuperTypeListEntry> entries =
        owner.psi == null ? List.of() : owner.psi.getSuperTypeListEntries();
    for (KtSuperTypeListEntry entry : entries) {
      Ty type = names.resolve(entry.getTypeReference(), owner.source);
      if (type.owner == null) {
        outside = true;
      } else {
        project.add(type.owner);
      }
    }
    return new Supertypes(project, outside);
  }

  private void link(Index index) {
    Map<Owner, List<Owner>> subtypes = new LinkedHashMap<>();
    for (Owner owner : index.owners) {
      for (Owner parent : supers(owner)) {
        subtypes.computeIfAbsent(parent, key -> new ArrayList<>()).add(owner);
      }
    }
    subtypes.forEach(
        (parent, children) -> {
          if (sealed(parent) && children.stream().allMatch(Hierarchy::plainObject)) {
            parent.listCases(children);
          }
        });
  }

  private static boolean sealed(Owner owner) {
    return owner.psi instanceof KtClass type && type.isSealed();
  }

  private static boolean plainObject(Owner owner) {
    return owner.psi instanceof KtObjectDeclaration object
        && !object.isCompanion()
        && object.getDeclarations().isEmpty();
  }
}
