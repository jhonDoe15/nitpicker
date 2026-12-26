package nitpicker.designfacts.resolve;

import com.sun.source.tree.AnnotatedTypeTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.ParameterizedTypeTree;
import com.sun.source.tree.Tree;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.model.Unit;
import nitpicker.designfacts.scope.Site;
import nitpicker.designfacts.syntax.Names;
import nitpicker.designfacts.syntax.Nullable;

public final class Project {
  private static final Set<String> MARKER_SUPERS =
      Set.of("Object", "Serializable", "Cloneable", "Record", "Enum");

  public final List<TypeInfo> types = new ArrayList<>();
  private final Map<String, List<TypeInfo>> byFqn = new HashMap<>();

  public Project(List<Unit> units) {
    for (Unit unit : units) {
      registerUnit(unit);
    }
  }

  private void registerUnit(Unit unit) {
    for (Tree declaration : unit.tree.getTypeDecls()) {
      if (declaration instanceof ClassTree tree) {
        register(unit, tree, null);
      }
    }
  }

  private void register(Unit unit, ClassTree tree, @Nullable TypeInfo outer) {
    TypeInfo info = new TypeInfo(unit, tree, outer);
    types.add(info);
    byFqn.computeIfAbsent(info.name.fqn(), key -> new ArrayList<>()).add(info);
    if (outer != null) {
      outer.relations.nested.put(info.name.simple(), info);
    }
    for (Tree member : tree.getMembers()) {
      if (member instanceof ClassTree nested) {
        register(unit, nested, info);
      }
    }
  }

  public @Nullable TypeInfo find(String fqn) {
    List<TypeInfo> found = byFqn.get(fqn);
    return found != null && found.size() == 1 ? found.get(0) : null;
  }

  public boolean known(String fqn) {
    return byFqn.containsKey(fqn);
  }

  public void link(TypeInfo type) {
    if (!type.relations.startLinking()) {
      return;
    }
    Tree extension = type.tree.getExtendsClause();
    if (extension != null) {
      linkSuper(type, extension, true);
    }
    for (Tree implemented : type.tree.getImplementsClause()) {
      linkSuper(type, implemented, false);
    }
  }

  private void linkSuper(TypeInfo type, Tree tree, boolean superclass) {
    TypeInfo resolved = resolveTree(tree, new Site(type.outer, type.unit, Set.of()));
    if (resolved != null) {
      type.relations.supers.add(resolved);
      if (superclass) {
        type.relations.extend(resolved);
      }
      return;
    }
    String name = Names.typeText(tree);
    if (!MARKER_SUPERS.contains(name.substring(name.lastIndexOf('.') + 1))) {
      type.relations.leaveSources(name);
    }
  }

  public @Nullable TypeInfo memberType(TypeInfo type, String name) {
    Deque<TypeInfo> queue = new ArrayDeque<>(List.of(type));
    Set<TypeInfo> seen = new HashSet<>();
    while (!queue.isEmpty()) {
      TypeInfo current = queue.poll();
      if (!seen.add(current)) {
        continue;
      }
      TypeInfo member = current.relations.nested.get(name);
      if (member != null) {
        return member;
      }
      link(current);
      queue.addAll(current.relations.supers);
    }
    return null;
  }

  public @Nullable TypeInfo resolveSimple(String name, Site site) {
    if (site.typeVars().contains(name)) {
      return null;
    }
    for (TypeInfo type = site.owner(); type != null; type = type.outer) {
      if (type.typeVars().contains(name)) {
        return null;
      }
      TypeInfo member = type.name.simple().equals(name) ? type : memberType(type, name);
      if (member != null) {
        return member;
      }
    }
    return imported(name, site.unit());
  }

  private @Nullable TypeInfo imported(String name, Unit unit) {
    String single = unit.single.get(name);
    if (single != null) {
      return find(single);
    }
    String samePackage = Names.qualify(unit.pkg, name);
    return known(samePackage) ? find(samePackage) : onDemand(name, unit);
  }

  private @Nullable TypeInfo onDemand(String name, Unit unit) {
    Set<TypeInfo> candidates = new LinkedHashSet<>();
    for (String base : unit.onDemand) {
      TypeInfo found = find(base + "." + name);
      if (found != null) {
        candidates.add(found);
      }
    }
    return candidates.size() == 1 ? candidates.iterator().next() : null;
  }

  public @Nullable TypeInfo resolveQualified(List<String> parts, Site site) {
    if (parts.isEmpty()) {
      return null;
    }
    TypeInfo first = resolveSimple(parts.get(0), site);
    if (first != null) {
      return walk(first, parts.subList(1, parts.size()));
    }
    for (int end = 2; end <= parts.size(); end++) {
      String fqn = String.join(".", parts.subList(0, end));
      if (known(fqn)) {
        TypeInfo found = find(fqn);
        return found == null ? null : walk(found, parts.subList(end, parts.size()));
      }
    }
    return null;
  }

  private @Nullable TypeInfo walk(TypeInfo start, List<String> rest) {
    TypeInfo current = start;
    for (String part : rest) {
      TypeInfo member = memberType(current, part);
      if (member == null) {
        return null;
      }
      current = member;
    }
    return current;
  }

  public @Nullable TypeInfo resolveTree(@Nullable Tree tree, Site site) {
    return switch (tree) {
      case IdentifierTree identifier -> resolveSimple(identifier.getName().toString(), site);
      case MemberSelectTree select -> resolveQualified(Names.segments(select), site);
      case ParameterizedTypeTree parameterized -> resolveTree(parameterized.getType(), site);
      case AnnotatedTypeTree annotated -> resolveTree(annotated.getUnderlyingType(), site);
      case null, default -> null;
    };
  }
}
