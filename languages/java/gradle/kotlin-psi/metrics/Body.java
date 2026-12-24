package nitpicker.kotlinpsi.metrics;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.List;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.tree.TokenSet;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtContainerNodeForControlStructureBody;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtLoopExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtWhenEntry;
import org.jetbrains.kotlin.psi.KtWhenExpression;

/**
 * Statement count, control nesting and complexity of one body; nested classes, lambdas and local
 * functions are not entered.
 */
final class Body {
  private static final TokenSet BRANCHING_OPERATORS =
      TokenSet.create(KtTokens.ANDAND, KtTokens.OROR, KtTokens.ELVIS);

  private record Visit(PsiElement element, int depth) {}

  private int statements;
  private int maxNesting;
  private int complexity = 1;
  private int blocks;

  Body(KtExpression root) {
    Deque<Visit> pending = new ArrayDeque<>(List.of(new Visit(root, 0)));
    while (!pending.isEmpty()) {
      enter(pending.pop(), pending);
    }
  }

  private void enter(Visit visit, Deque<Visit> pending) {
    PsiElement element = visit.element();
    if (isUnitOfItsOwn(element)) {
      return;
    }
    int depth = isControl(element) ? visit.depth() + 1 : visit.depth();
    count(element, depth);
    for (PsiElement child : element.getChildren()) {
      pending.push(new Visit(child, depth));
    }
  }

  int statements() {
    return statements;
  }

  int maxNesting() {
    return maxNesting;
  }

  int complexity() {
    return complexity;
  }

  boolean hasControlFlow() {
    return complexity > 1 || maxNesting > 0 || blocks > 0;
  }

  private void count(PsiElement element, int depth) {
    maxNesting = Math.max(maxNesting, depth);
    blocks += element instanceof KtBlockExpression ? 1 : 0;
    complexity += addsPath(element) ? 1 : 0;
    statements += statementsIn(element);
  }

  private static boolean isUnitOfItsOwn(PsiElement element) {
    return element instanceof KtClassOrObject
        || element instanceof KtLambdaExpression
        || element instanceof KtNamedFunction;
  }

  private static boolean addsPath(PsiElement element) {
    if (element instanceof KtBinaryExpression binary) {
      return BRANCHING_OPERATORS.contains(binary.getOperationToken());
    }
    if (element instanceof KtWhenEntry entry) {
      return !entry.isElse();
    }
    return element instanceof KtIfExpression
        || element instanceof KtLoopExpression
        || element instanceof KtCatchClause;
  }

  private static int statementsIn(PsiElement element) {
    if (element instanceof KtBlockExpression block) {
      return block.getStatements().size();
    }
    if (element instanceof KtIfExpression branch) {
      return unbraced(branch, branch.getThen()) + unbraced(branch, branch.getElse());
    }
    if (element instanceof KtLoopExpression loop) {
      return unbraced(loop, loop.getBody());
    }
    return element instanceof KtWhenEntry entry
        ? unbraced(entry.getParent(), entry.getExpression())
        : 0;
  }

  /** A branch without braces is a statement of its own when the construct is a statement. */
  private static int unbraced(PsiElement construct, @Nullable KtExpression branch) {
    boolean braced = branch == null || branch instanceof KtBlockExpression;
    return !braced && isStatement(construct) ? 1 : 0;
  }

  private static boolean isStatement(PsiElement construct) {
    PsiElement parent = construct.getParent();
    return parent instanceof KtBlockExpression
        || parent instanceof KtContainerNodeForControlStructureBody
        || parent instanceof KtWhenEntry;
  }

  private static boolean isControl(PsiElement element) {
    return (element instanceof KtIfExpression && !isElseIf(element))
        || element instanceof KtLoopExpression
        || element instanceof KtWhenExpression
        || element instanceof KtCatchClause;
  }

  private static boolean isElseIf(PsiElement element) {
    return element.getParent() instanceof KtContainerNodeForControlStructureBody container
        && container.getParent() instanceof KtIfExpression outer
        && outer.getElse() == element;
  }
}
