package nitpicker.kotlinpsi.design.judge;

import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.KtNodeTypes;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtConstantExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtThrowExpression;

final class YesNo {
  private static final Set<String> PANICS = Set.of("error", "TODO");

  private YesNo() {}

  static boolean selects(@Nullable KtExpression arm) {
    KtExpression answer = Ps.parens(arm);
    if (answer instanceof KtBlockExpression block) {
      List<KtExpression> statements = block.getStatements();
      if (statements.isEmpty()) {
        return false;
      }
      answer = statements.size() == 1 ? Ps.parens(statements.get(0)) : null;
    }
    return !panics(answer) && !answers(answer);
  }

  private static boolean panics(@Nullable KtExpression answer) {
    if (answer instanceof KtCallExpression call) {
      KtExpression callee = call.getCalleeExpression();
      return callee != null && PANICS.contains(callee.getText());
    }
    return answer instanceof KtThrowExpression;
  }

  private static boolean answers(@Nullable KtExpression arm) {
    KtExpression answer =
        arm instanceof KtReturnExpression back ? Ps.parens(back.getReturnedExpression()) : arm;
    return answer instanceof KtConstantExpression constant
        && constant.getNode().getElementType() == KtNodeTypes.BOOLEAN_CONSTANT;
  }
}
