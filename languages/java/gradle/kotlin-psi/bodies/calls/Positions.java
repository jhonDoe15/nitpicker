package nitpicker.kotlinpsi.bodies.calls;

import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtContainerNodeForControlStructureBody;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtExpressionWithLabel;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtThrowExpression;
import org.jetbrains.kotlin.psi.KtWhenEntry;

final class Positions {
  private Positions() {}

  static KtExpression settled(KtExpression start) {
    KtExpression current = start;
    KtExpression outer = yieldedTo(current);
    while (outer != null) {
      current = outer;
      outer = yieldedTo(current);
    }
    return current;
  }

  private static @Nullable KtExpression yieldedTo(KtExpression current) {
    PsiElement parent = current.getParent();
    if (parent instanceof KtContainerNodeForControlStructureBody
        && parent.getParent() instanceof KtIfExpression branching) {
      return branching;
    }
    if (parent instanceof KtWhenEntry) {
      return (KtExpression) parent.getParent();
    }
    if (parent instanceof KtBinaryExpression elvis && jumpElvis(elvis, current)) {
      return elvis;
    }
    return parent instanceof KtReturnExpression returned && returned.getLabelName() != null
        ? returned
        : null;
  }

  private static boolean jumpElvis(KtBinaryExpression elvis, KtExpression current) {
    KtExpression right = elvis.getRight();
    return elvis.getOperationToken() == KtTokens.ELVIS
        && elvis.getLeft() == current
        && (right instanceof KtExpressionWithLabel || right instanceof KtThrowExpression);
  }

  static boolean statementPosition(KtExpression expression) {
    PsiElement parent = expression.getParent();
    return parent instanceof KtBlockExpression
        || parent instanceof KtContainerNodeForControlStructureBody;
  }

  static boolean lambdaResult(KtExpression expression) {
    if (expression instanceof KtReturnExpression) {
      return true;
    }
    return expression.getParent() instanceof KtBlockExpression block
        && block.getParent() instanceof KtFunctionLiteral
        && Shapes.lastStatement(block) == expression;
  }
}
