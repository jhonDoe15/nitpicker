package nitpicker.designfacts.scan;

import com.sun.source.tree.ArrayAccessTree;
import com.sun.source.tree.AssignmentTree;
import com.sun.source.tree.CompoundAssignmentTree;
import com.sun.source.tree.ConditionalExpressionTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.UnaryTree;
import com.sun.source.util.TreeScanner;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import nitpicker.designfacts.model.Ty;
import nitpicker.designfacts.resolve.Typer;
import nitpicker.designfacts.scope.Ctx;
import nitpicker.designfacts.scope.Local;
import nitpicker.designfacts.syntax.MutableTypes;
import nitpicker.designfacts.syntax.Names;
import nitpicker.designfacts.syntax.Nullable;

public final class Mutations {
  private static final Set<String> MUTATORS =
      Set.of(
          "add",
          "addAll",
          "addFirst",
          "addLast",
          "push",
          "pop",
          "put",
          "putAll",
          "putIfAbsent",
          "remove",
          "removeAll",
          "removeIf",
          "removeFirst",
          "removeLast",
          "retainAll",
          "clear",
          "set",
          "sort",
          "replaceAll",
          "compute",
          "computeIfAbsent",
          "computeIfPresent",
          "merge",
          "poll",
          "pollFirst",
          "pollLast",
          "offer",
          "offerFirst",
          "offerLast",
          "append",
          "insert",
          "delete",
          "deleteCharAt",
          "setCharAt",
          "setLength",
          "reverse");
  private static final Map<String, Set<String>> STATIC_MUTATORS =
      Map.of(
          "Collections", Set.of("sort", "shuffle", "reverse", "swap", "fill", "addAll"),
          "Arrays", Set.of("sort", "fill"));
  private static final Set<String> VIEWS =
      Set.of(
          "iterator",
          "listIterator",
          "descendingIterator",
          "subList",
          "entrySet",
          "keySet",
          "values",
          "headMap",
          "tailMap",
          "subMap",
          "headSet",
          "tailSet",
          "subSet",
          "descendingMap",
          "descendingSet",
          "navigableKeySet",
          "descendingKeySet");

  private final Typer typer;
  private final Ctx ctx;
  private final Set<String> reassigned = new HashSet<>();
  private final IdentityHashMap<Tree, Body.CallFact> facts = new IdentityHashMap<>();
  private final IdentityHashMap<Tree, String> pending = new IdentityHashMap<>();
  private final IdentityHashMap<Local, List<Body.CallFact>> aliases = new IdentityHashMap<>();

  public Mutations(Typer typer, Ctx ctx, Tree block) {
    this.typer = typer;
    this.ctx = ctx;
    new TreeScanner<Void, Void>() {
      @Override
      public Void visitAssignment(AssignmentTree tree, Void unused) {
        markReassigned(tree.getVariable());
        return super.visitAssignment(tree, null);
      }

      @Override
      public Void visitCompoundAssignment(CompoundAssignmentTree tree, Void unused) {
        markReassigned(tree.getVariable());
        return super.visitCompoundAssignment(tree, null);
      }

      @Override
      public Void visitUnary(UnaryTree tree, Void unused) {
        if (isStep(tree)) {
          markReassigned(tree.getExpression());
        }
        return super.visitUnary(tree, null);
      }
    }.scan(block, null);
  }

  public static boolean isStep(UnaryTree tree) {
    return tree.getKind().name().contains("CREMENT");
  }

  private void markReassigned(Tree variable) {
    if (Names.unparen(variable) instanceof IdentifierTree identifier) {
      reassigned.add(identifier.getName().toString());
    }
  }

  public void register(Tree call, Body.CallFact fact) {
    fact.mutate(pending.remove(call));
    facts.put(call, fact);
  }

  public void declared(String name, @Nullable Tree initializer) {
    Local local = Objects.requireNonNull(ctx.lookup(name));
    aliases.remove(local);
    List<Body.CallFact> found = new ArrayList<>();
    collect(initializer, found);
    if (!(found.isEmpty() || reassigned.contains(name))) {
      aliases.put(local, found);
    }
  }

  private void collect(@Nullable Tree initializer, List<Body.CallFact> found) {
    Tree value = initializer == null ? null : Names.unwrap(initializer);
    if (value instanceof ConditionalExpressionTree conditional) {
      collect(conditional.getTrueExpression(), found);
      collect(conditional.getFalseExpression(), found);
      return;
    }
    Body.CallFact fact = value == null ? null : facts.get(value);
    if (fact != null) {
      found.add(fact);
    }
  }

  public void invoked(MethodInvocationTree tree) {
    if (!(tree.getMethodSelect() instanceof MemberSelectTree select)) {
      return;
    }
    String name = select.getIdentifier().toString();
    Tree receiver = Names.unparen(select.getExpression());
    if (staticMutator(receiver, name) && !tree.getArguments().isEmpty()) {
      attach(tree.getArguments().get(0), name);
    } else if (MUTATORS.contains(name)) {
      mutated(receiver, name);
    }
  }

  private boolean staticMutator(Tree receiver, String name) {
    if (!(receiver instanceof IdentifierTree identifier)) {
      return false;
    }
    String word = identifier.getName().toString();
    Set<String> names = STATIC_MUTATORS.getOrDefault(word, Set.of());
    return names.contains(name)
        && ctx.lookup(word) == null
        && typer.lookup.bareField(word, ctx.owner) == null
        && typer.project.resolveSimple(word, ctx.site()) == null;
  }

  private void mutated(Tree receiver, String how) {
    Tree source = viewSource(receiver);
    if (source != receiver) {
      attach(source, how);
      return;
    }
    Ty ty = typer.typeOf(receiver, ctx);
    if (ty.type() == null && MutableTypes.RECEIVERS.contains(ty.raw())) {
      attach(receiver, how);
    }
  }

  private Tree viewSource(Tree receiver) {
    Tree current = receiver;
    while (current instanceof MethodInvocationTree call && isView(call)) {
      current = Names.unparen(((MemberSelectTree) call.getMethodSelect()).getExpression());
    }
    return current;
  }

  private boolean isView(MethodInvocationTree call) {
    return call.getMethodSelect() instanceof MemberSelectTree select
        && VIEWS.contains(select.getIdentifier().toString())
        && typer.calls.resolve(call, ctx).target() == null;
  }

  public void assigned(Tree variable) {
    Tree target = Names.unparen(variable);
    if (target instanceof ArrayAccessTree access) {
      Tree array = Names.unparen(access.getExpression());
      if (typer.typeOf(array, ctx).isArray()) {
        attach(array, "assign");
      }
    } else if (target instanceof MemberSelectTree select) {
      Tree base = Names.unparen(select.getExpression());
      if (typer.typeOf(base, ctx).type() != null) {
        attach(base, "assign");
      }
    }
  }

  private void attach(Tree target, String how) {
    Tree value = Names.unwrap(target);
    if (value instanceof ConditionalExpressionTree conditional) {
      attach(conditional.getTrueExpression(), how);
      attach(conditional.getFalseExpression(), how);
      return;
    }
    List<Body.CallFact> found = aliased(value);
    for (Body.CallFact fact : found) {
      fact.mutate(how);
    }
    if (found.isEmpty() && value instanceof MethodInvocationTree) {
      pending.putIfAbsent(value, how);
    }
  }

  private List<Body.CallFact> aliased(Tree value) {
    Local local =
        value instanceof IdentifierTree identifier
            ? ctx.lookup(identifier.getName().toString())
            : null;
    return local == null ? List.of() : aliases.getOrDefault(local, List.of());
  }
}
