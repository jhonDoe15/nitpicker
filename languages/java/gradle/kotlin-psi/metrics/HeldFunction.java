package nitpicker.kotlinpsi.metrics;

import static nitpicker.kotlinpsi.syntax.Shapes.selected;

import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFunction;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtValueArgument;

final class HeldFunction {
  private HeldFunction() {}

  static @Nullable KtFunction of(KtProperty property) {
    if (property.getInitializer() == null) {
      return lastLambda(property.getDelegateExpression());
    }
    KtExpression initializer = KtPsiUtil.safeDeparenthesize(property.getInitializer());
    if (initializer instanceof KtLambdaExpression lambda) {
      return lambda.getFunctionLiteral();
    }
    if (initializer instanceof KtNamedFunction function && function.getName() == null) {
      return function;
    }
    return new Body(initializer).hasControlFlow() ? null : lastLambda(initializer);
  }

  private static @Nullable KtFunctionLiteral lastLambda(@Nullable KtExpression holder) {
    if (!(selected(holder) instanceof KtCallExpression call)) {
      return null;
    }
    KtFunctionLiteral last = null;
    for (KtValueArgument argument : call.getValueArguments()) {
      if (argument.getArgumentExpression() instanceof KtLambdaExpression lambda) {
        last = lambda.getFunctionLiteral();
      }
    }
    return last;
  }
}
