package nitpicker.kotlinpsi.design.walk;

import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.design.collect.Branches;
import nitpicker.kotlinpsi.design.collect.Uses;
import nitpicker.kotlinpsi.design.lookup.Arity;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.resolve.CallResolver;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtAnnotationEntry;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableReferenceExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtConstructorDelegationCall;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFinallySection;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtSuperTypeCallEntry;
import org.jetbrains.kotlin.psi.KtTryExpression;
import org.jetbrains.kotlin.psi.KtTypeReference;
import org.jetbrains.kotlin.psi.ValueArgument;

public final class Walk {
  public record Trace(
      List<Object> calls,
      Set<String> own,
      Set<String> references,
      List<Object> reads,
      List<Object> uses) {}

  private final Ctx ctx;
  private final Fun function;
  private final Recorder recorder;
  private final Fields fields;
  private final Arguments arguments;

  private Walk(Ctx ctx, Fun function, Uses uses) {
    this.ctx = ctx;
    this.function = function;
    this.recorder = new Recorder(ctx, function);
    Scope scope = new Scope(ctx, function);
    this.fields = new Fields(scope, uses, recorder);
    this.arguments = new Arguments(scope, uses, this::visit);
  }

  public static Trace of(Ctx ctx, Fun function) {
    Uses uses = new Uses(ctx, function);
    Walk walk = new Walk(ctx, function, uses);
    walk.run();
    Fields fields = walk.fields;
    return new Trace(
        walk.recorder.calls(), fields.own(), fields.references(), fields.reads(), uses.facts());
  }

  private void run() {
    if (function.psi == function.owner.psi) {
      fields.declared();
    }
    for (PsiElement root : function.roots) {
      visit(root);
    }
  }

  private void visit(@Nullable PsiElement element) {
    if (element instanceof KtQualifiedExpression qualified) {
      qualified(qualified);
    } else if (element instanceof KtCallExpression call) {
      call(call, null);
    } else if (element instanceof KtNameReferenceExpression name) {
      fields.bare(name);
    } else if (element instanceof KtCallableReferenceExpression reference) {
      reference(reference);
    } else if (element != null) {
      other(element);
    }
  }

  private void other(PsiElement element) {
    if (element instanceof KtTryExpression attempt) {
      attempt(attempt);
    } else if (element instanceof KtLambdaExpression lambda) {
      lambda(lambda);
    } else if (element instanceof KtSuperTypeCallEntry entry) {
      Owner type = ctx.names.resolve(entry.getTypeReference(), function.owner.source).owner;
      delegation(type, entry.getValueArguments());
    } else if (element instanceof KtConstructorDelegationCall call) {
      delegation(call.isCallToThis() ? function.owner : null, call.getValueArguments());
    } else {
      inside(element);
    }
  }

  private void inside(PsiElement element) {
    if (Branches.conditional(element)) {
      recorder.branches.visit(element, this::visit);
    } else if (!(element instanceof KtTypeReference || element instanceof KtAnnotationEntry)) {
      children(element);
    }
  }

  private void children(PsiElement element) {
    for (PsiElement child : element.getChildren()) {
      visit(child);
    }
  }

  private void lambda(KtLambdaExpression lambda) {
    if (ctx.lambdas.transparent(lambda)) {
      children(lambda);
    } else {
      recorder.outsideFinally(() -> children(lambda));
    }
  }

  private void reference(KtCallableReferenceExpression expression) {
    Fun target = ctx.references.function(expression);
    fields.refer(target == null ? Set.of() : Set.of(target));
    visit(expression.getReceiverExpression());
  }

  private void attempt(KtTryExpression expression) {
    visit(expression.getTryBlock());
    for (KtCatchClause clause : expression.getCatchClauses()) {
      visit(clause.getCatchBody());
    }
    KtFinallySection last = expression.getFinallyBlock();
    if (last != null) {
      recorder.inFinally(() -> visit(last.getFinalExpression()));
    }
  }

  private void delegation(@Nullable Owner type, List<? extends ValueArgument> values) {
    arguments.forward(
        values, type == null ? null : ctx.calls.constructor(type, Arity.args(values)).target());
  }

  private void qualified(KtQualifiedExpression q) {
    KtExpression receiver = q.getReceiverExpression();
    KtExpression selector = q.getSelectorExpression();
    Owner type = ctx.bindings.staticOwner(receiver);
    if (type == null) {
      receiver(receiver);
    }
    if (selector instanceof KtCallExpression call) {
      call(call, type == null ? receiver : null);
    } else if (!(selector instanceof KtNameReferenceExpression name)) {
      visit(selector);
    } else if (type == null) {
      fields.ofValue(q, name.getReferencedName());
    } else {
      fields.ofStatic(q, type, name.getReferencedName());
    }
  }

  private void receiver(KtExpression receiver) {
    if (Ps.parens(receiver) instanceof KtNameReferenceExpression name) {
      fields.receiver(name);
    } else {
      visit(receiver);
    }
  }

  private void call(KtCallExpression call, @Nullable KtExpression receiver) {
    String name = Ps.name(call);
    if (name == null) {
      children(call);
      return;
    }
    CallResolver.Resolved resolved = ctx.calls.resolve(call);
    if (receiver != null) {
      fields.called(receiver, call, name);
    }
    arguments.forward(call.getValueArguments(), resolved.target());
    if (receiver != null && "use".equals(name)) {
      recorder.closeAfterUse(receiver, call);
    }
    recorder.call(call, resolved, receiver);
  }
}
