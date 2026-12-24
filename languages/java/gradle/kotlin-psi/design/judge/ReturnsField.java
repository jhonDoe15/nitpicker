package nitpicker.kotlinpsi.design.judge;

import static nitpicker.kotlinpsi.syntax.Psi.isNamed;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Deque;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtWhenEntry;
import org.jetbrains.kotlin.psi.KtWhenExpression;

public final class ReturnsField {
  private static final Set<String> SCOPED = Set.of("synchronized", "withLock", "run", "let");

  private ReturnsField() {}

  public static @Nullable String of(Ctx ctx, Fun function) {
    String known = function.accessor == null ? null : function.accessor.returnsField();
    return known != null || function.constructor() ? known : onlyField(ctx, function);
  }

  private static @Nullable String onlyField(Ctx ctx, Fun function) {
    Set<String> names = new LinkedHashSet<>();
    for (KtExpression returned : leaves(returned(function))) {
      Prop prop = fieldOf(ctx, function, returned);
      if (prop != null && prop.owner == function.owner && prop.field) {
        names.add(prop.name);
      }
    }
    return names.size() == 1 ? names.iterator().next() : null;
  }

  private static List<KtExpression> leaves(List<KtExpression> returned) {
    List<KtExpression> leaves = new ArrayList<>();
    Deque<KtExpression> pending = new ArrayDeque<>(returned);
    while (!pending.isEmpty()) {
      KtExpression expression = pending.pop();
      List<KtExpression> inner = branches(Ps.strip(expression));
      if (inner == null) {
        leaves.add(expression);
      } else {
        pending.addAll(inner.stream().filter(Objects::nonNull).toList());
      }
    }
    return leaves;
  }

  private static @Nullable List<KtExpression> branches(@Nullable KtExpression expression) {
    if (expression instanceof KtIfExpression branch) {
      return Arrays.asList(branch.getThen(), branch.getElse());
    }
    if (expression instanceof KtWhenExpression choice) {
      return choice.getEntries().stream().map(KtWhenEntry::getExpression).toList();
    }
    if (expression instanceof KtBlockExpression block) {
      return Collections.singletonList(Shapes.lastStatement(block));
    }
    return expression instanceof KtCallExpression call
            && isNamed(call.getCalleeExpression(), SCOPED)
        ? Collections.singletonList(Ps.lambdaResult(call))
        : null;
  }

  private static List<KtExpression> returned(Fun function) {
    List<KtExpression> expressions = new ArrayList<>();
    for (PsiElement root : function.roots) {
      if (root instanceof KtBlockExpression) {
        expressions.addAll(returns(function, root));
      } else {
        expressions.add((KtExpression) root);
      }
    }
    return expressions;
  }

  private static List<KtExpression> returns(Fun function, PsiElement block) {
    List<KtExpression> expressions = new ArrayList<>();
    for (KtReturnExpression statement :
        PsiTreeUtil.findChildrenOfType(block, KtReturnExpression.class)) {
      KtExpression value = statement.getReturnedExpression();
      if (value != null && statement.getLabeledExpression() == null && own(function, statement)) {
        expressions.add(value);
      }
    }
    return expressions;
  }

  private static boolean own(Fun function, KtReturnExpression statement) {
    PsiElement host =
        PsiTreeUtil.getParentOfType(statement, KtFunctionLiteral.class, KtNamedFunction.class);
    return host == function.psi || host == null;
  }

  private static @Nullable Prop fieldOf(Ctx ctx, Fun function, KtExpression returned) {
    KtExpression e = Ps.strip(returned);
    if (e instanceof KtNameReferenceExpression name) {
      return ctx.bindings.bind(name).field();
    }
    return !function.owner.module()
            && e instanceof KtDotQualifiedExpression dot
            && Ps.strip(dot.getReceiverExpression()) instanceof KtThisExpression
            && dot.getSelectorExpression() instanceof KtNameReferenceExpression selector
        ? ctx.members.prop(function.owner, selector.getReferencedName())
        : null;
  }
}
