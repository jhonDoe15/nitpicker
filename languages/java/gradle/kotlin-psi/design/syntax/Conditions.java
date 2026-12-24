package nitpicker.kotlinpsi.design.syntax;

import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtWhenCondition;
import org.jetbrains.kotlin.psi.KtWhenExpression;
import org.jetbrains.kotlin.psi.KtWhileExpressionBase;

public final class Conditions {
  private Conditions() {}

  public static boolean decided(PsiElement read) {
    PsiElement p = read.getParent();
    while (!closesCondition(p)) {
      if (p instanceof KtWhenCondition || isLogical(p) || isAskedBy(p, read)) {
        return true;
      }
      p = p.getParent();
    }
    return false;
  }

  private static boolean closesCondition(PsiElement p) {
    return p instanceof KtBlockExpression || p instanceof KtDeclaration;
  }

  private static boolean isLogical(PsiElement p) {
    if (!(p instanceof KtBinaryExpression binary)) {
      return false;
    }
    Object token = binary.getOperationToken();
    return token == KtTokens.ANDAND || token == KtTokens.OROR;
  }

  private static boolean isAskedBy(PsiElement p, PsiElement read) {
    KtExpression condition = conditionOf(p);
    return condition != null && PsiTreeUtil.isAncestor(condition, read, false);
  }

  private static @Nullable KtExpression conditionOf(PsiElement p) {
    if (p instanceof KtIfExpression branch) {
      return branch.getCondition();
    }
    if (p instanceof KtWhileExpressionBase loop) {
      return loop.getCondition();
    }
    return p instanceof KtWhenExpression choice ? choice.getSubjectExpression() : null;
  }
}
