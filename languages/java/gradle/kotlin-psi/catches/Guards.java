package nitpicker.kotlinpsi.catches;

import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtIsExpression;
import org.jetbrains.kotlin.psi.KtPrefixExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtWhenCondition;
import org.jetbrains.kotlin.psi.KtWhenConditionIsPattern;
import org.jetbrains.kotlin.psi.KtWhenConditionWithExpression;
import org.jetbrains.kotlin.psi.KtWhenEntry;
import org.jetbrains.kotlin.psi.KtWhenExpression;

record Guards(String caught, boolean cancellation) {
  boolean in(KtExpression condition) {
    KtExpression plain = KtPsiUtil.safeDeparenthesize(condition);
    while (plain instanceof KtPrefixExpression prefix
        && prefix.getOperationToken() == KtTokens.EXCL) {
      plain = KtPsiUtil.safeDeparenthesize(prefix.getBaseExpression());
    }
    if (plain instanceof KtIsExpression test) {
      return isCaught(test.getLeftHandSide());
    }
    return cancellation && "isActive".equals(nameOf(Shapes.selected(plain)));
  }

  boolean in(KtWhenExpression choice) {
    boolean subject = isCaught(choice.getSubjectExpression());
    for (KtWhenEntry entry : choice.getEntries()) {
      for (KtWhenCondition condition : entry.getConditions()) {
        if ((subject && condition instanceof KtWhenConditionIsPattern) || in(condition)) {
          return true;
        }
      }
    }
    return false;
  }

  private boolean in(KtWhenCondition condition) {
    return condition instanceof KtWhenConditionWithExpression test && in(test.getExpression());
  }

  private boolean isCaught(@Nullable KtExpression expression) {
    return expression != null && caught.equals(nameOf(KtPsiUtil.safeDeparenthesize(expression)));
  }
}
