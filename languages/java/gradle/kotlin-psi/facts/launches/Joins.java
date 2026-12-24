package nitpicker.kotlinpsi.facts.launches;

import java.util.Set;
import java.util.stream.Stream;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtContainerNodeForControlStructureBody;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtWhenEntry;

record Joins(KtCallExpression launch, KtLambdaExpression block) {
  private static final Set<String> NAMES =
      Set.of("join", "await", "cancelAndJoin", "joinAll", "awaitAll");
  private static final Set<String> RUNNING_ONCE = Set.of("run", "apply", "with", "synchronized");

  static boolean isJoin(KtCallExpression call) {
    return Invocations.calls(call, NAMES);
  }

  boolean ends(KtCallExpression call, String holder) {
    return isJoin(call)
        && call.getTextOffset() > launch.getTextOffset()
        && joins(call, Set.of(holder))
        && always(call);
  }

  private boolean always(PsiElement join) {
    for (PsiElement region = join; region != block; region = region.getParent()) {
      if (isConditional(region) && !PsiTreeUtil.isAncestor(region, launch, false)) {
        return false;
      }
    }
    return true;
  }

  private static boolean joins(KtCallExpression call, Set<String> holder) {
    return Trees.mentions(Psi.receiverOf(call), holder)
        || call.getValueArguments().stream()
            .anyMatch(argument -> Trees.mentions(argument.getArgumentExpression(), holder))
        || isInsideLoopOver(call, holder);
  }

  private static boolean isInsideLoopOver(PsiElement call, Set<String> holder) {
    PsiElement parent = call.getParent();
    while (!Trees.isBoundary(parent)) {
      if (Trees.mentions(iteratedBy(parent), holder)) {
        return true;
      }
      parent = parent.getParent();
    }
    return false;
  }

  private static @Nullable PsiElement iteratedBy(PsiElement element) {
    if (element instanceof KtForExpression loop) {
      return loop.getLoopRange();
    }
    KtCallExpression host =
        element instanceof KtLambdaExpression lambda ? Invocations.around(lambda) : null;
    return host == null ? null : Psi.receiverOf(host);
  }

  private static boolean runs(KtCallExpression host) {
    return Stream.of(ImplicitScope.NESTED, ImplicitScope.TRANSPARENT, RUNNING_ONCE)
        .anyMatch(names -> Invocations.calls(host, names));
  }

  private static boolean isConditional(PsiElement element) {
    if (element instanceof KtLambdaExpression lambda) {
      KtCallExpression host = Invocations.around(lambda);
      return host == null || !runs(host);
    }
    return element instanceof KtContainerNodeForControlStructureBody
        || element instanceof KtWhenEntry
        || element instanceof KtCatchClause
        || (element.getParent() instanceof KtBinaryExpression binary
            && binary.getRight() == element
            && Trees.isShortCircuit(binary));
  }
}
