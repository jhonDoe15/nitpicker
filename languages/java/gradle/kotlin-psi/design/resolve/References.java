package nitpicker.kotlinpsi.design.resolve;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableReferenceExpression;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtObjectDeclaration;

public final class References {
  private final Ctx ctx;
  private final Map<Prop, Set<Fun>> tables = new HashMap<>();

  References(Ctx ctx) {
    this.ctx = ctx;
  }

  public @Nullable Fun function(KtCallableReferenceExpression reference) {
    String name = reference.getCallableReference().getReferencedName();
    KtExpression receiver = reference.getReceiverExpression();
    if (receiver == null) {
      return bare(reference, name);
    }
    Owner named = ctx.bindings.staticOwner(receiver);
    Owner type = named == null ? ctx.typer.typeOf(receiver).owner : named;
    return type == null ? null : only(ctx.members.funs(type, name));
  }

  public Set<Fun> table(Prop prop) {
    boolean held =
        prop.owner.module()
            || (prop.owner.psi instanceof KtObjectDeclaration object && object.isCompanion());
    return held && !prop.isVar ? tables.computeIfAbsent(prop, this::referencedBy) : Set.of();
  }

  private Set<Fun> referencedBy(Prop prop) {
    Set<Fun> found = new LinkedHashSet<>();
    collectReferences(prop.source(), found);
    return found;
  }

  public Set<Fun> initializers(Owner module) {
    Set<Fun> found = new LinkedHashSet<>();
    for (Prop prop : module.props.values()) {
      collectReferences(prop.source(), found);
      for (KtCallExpression call : within(prop.source(), KtCallExpression.class)) {
        add(found, ctx.calls.target(call));
      }
    }
    return found;
  }

  private void collectReferences(@Nullable KtExpression root, Set<Fun> out) {
    for (KtCallableReferenceExpression reference :
        within(root, KtCallableReferenceExpression.class)) {
      add(out, function(reference));
    }
  }

  private static <T extends PsiElement> List<T> within(@Nullable KtExpression root, Class<T> type) {
    List<T> found = new ArrayList<>();
    if (type.isInstance(root)) {
      found.add(type.cast(root));
    }
    found.addAll(PsiTreeUtil.findChildrenOfType(root, type));
    return found;
  }

  private static void add(Set<Fun> out, @Nullable Fun function) {
    if (function != null) {
      out.add(function);
    }
  }

  private @Nullable Fun bare(KtCallableReferenceExpression reference, String name) {
    if (shadowed(reference, name)) {
      return null;
    }
    Source source = ctx.sourceOf(reference);
    List<Fun> candidates = new ArrayList<>(ctx.calls.plainTopLevel(name, source));
    Owner type = ctx.names.lookup(name, reference, source);
    if (type != null && type.constructible()) {
      if (!candidates.isEmpty()) {
        return null;
      }
      candidates.addAll(type.constructors);
    }
    return only(candidates);
  }

  private boolean shadowed(PsiElement at, String name) {
    for (PsiElement p = at.getParent(); p != null; p = p.getParent()) {
      if (p instanceof KtBlockExpression block && Ps.declaresFunction(block, name)) {
        return true;
      }
      if (p instanceof KtClassOrObject type && mayDeclare(ctx.index.byPsi.get(type), name)) {
        return true;
      }
    }
    return false;
  }

  private boolean mayDeclare(@Nullable Owner owner, String name) {
    return owner == null || ctx.members.hasMember(owner, name);
  }

  private static @Nullable Fun only(List<Fun> candidates) {
    return candidates.size() == 1 ? candidates.get(0) : null;
  }
}
