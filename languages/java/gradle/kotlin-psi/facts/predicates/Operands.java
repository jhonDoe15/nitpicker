package nitpicker.kotlinpsi.facts.predicates;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtThisExpression;

final class Operands {
  private Operands() {}

  static List<KtExpression> of(KtBinaryExpression chain) {
    List<KtExpression> operands = new ArrayList<>();
    Deque<KtExpression> open = new ArrayDeque<>(List.of(chain));
    while (!open.isEmpty()) {
      KtExpression plain = KtPsiUtil.safeDeparenthesize(open.pop());
      if (plain instanceof KtBinaryExpression binary
          && binary.getOperationToken() == chain.getOperationToken()) {
        open.push(binary.getRight());
        open.push(binary.getLeft());
      } else {
        operands.add(plain);
      }
    }
    return operands;
  }

  static boolean isStable(KtExpression operand) {
    KtExpression plain = KtPsiUtil.safeDeparenthesize(operand);
    while (plain instanceof KtDotQualifiedExpression dotted
        && dotted.getSelectorExpression() instanceof KtNameReferenceExpression) {
      plain = KtPsiUtil.safeDeparenthesize(dotted.getReceiverExpression());
    }
    return plain instanceof KtNameReferenceExpression || plain instanceof KtThisExpression;
  }
}
