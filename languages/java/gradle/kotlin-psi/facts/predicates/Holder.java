package nitpicker.kotlinpsi.facts.predicates;

import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtContainerNode;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtPrefixExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtReturnExpression;

final class Holder {
  static final String RETURN = "return";

  private Holder() {}

  static String of(PsiElement predicate) {
    PsiElement whole = predicate;
    for (PsiElement wider = widened(whole); wider != null; wider = widened(whole)) {
      whole = wider;
    }
    PsiElement parent = whole.getParent();
    if (parent instanceof KtReturnExpression || parent instanceof KtDeclarationWithBody) {
      return RETURN;
    }
    if (parent instanceof KtProperty) {
      return "variable";
    }
    if (isLambdaResult(parent, whole)) {
      return "lambda";
    }
    return isAssigned(parent, whole) ? "assign" : "other";
  }

  static boolean isLogical(KtBinaryExpression expression) {
    return expression.getOperationToken() == KtTokens.OROR
        || expression.getOperationToken() == KtTokens.ANDAND;
  }

  private static @Nullable PsiElement widened(PsiElement part) {
    PsiElement parent = part.getParent();
    if (parent instanceof KtContainerNode) {
      return parent.getParent() instanceof KtIfExpression choice && decides(choice, part)
          ? choice
          : null;
    }
    return parent instanceof KtParenthesizedExpression || isOperator(parent) ? parent : null;
  }

  private static boolean decides(KtIfExpression choice, PsiElement part) {
    return choice.getElse() != null && choice.getCondition() == part;
  }

  private static boolean isOperator(PsiElement parent) {
    return (parent instanceof KtBinaryExpression binary && isLogical(binary))
        || (parent instanceof KtPrefixExpression prefix
            && prefix.getOperationToken() == KtTokens.EXCL);
  }

  private static boolean isLambdaResult(PsiElement parent, PsiElement whole) {
    return parent instanceof KtBlockExpression block
        && block.getParent() instanceof KtFunctionLiteral
        && block.getStatements().indexOf(whole) == block.getStatements().size() - 1;
  }

  private static boolean isAssigned(PsiElement parent, PsiElement whole) {
    return parent instanceof KtBinaryExpression assignment
        && assignment.getOperationToken() == KtTokens.EQ
        && assignment.getRight() == whole;
  }
}
