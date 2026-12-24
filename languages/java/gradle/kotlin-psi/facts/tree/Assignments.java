package nitpicker.kotlinpsi.facts.tree;

import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtUnaryExpression;

public final class Assignments {
  private static final Set<Object> OPERATORS =
      Set.of(
          KtTokens.EQ,
          KtTokens.PLUSEQ,
          KtTokens.MINUSEQ,
          KtTokens.MULTEQ,
          KtTokens.DIVEQ,
          KtTokens.PERCEQ);

  private static final Set<Object> STEPS = Set.of(KtTokens.PLUSPLUS, KtTokens.MINUSMINUS);

  private Assignments() {}

  public record Target(String name, boolean viaThis, @Nullable String label) {}

  public static boolean isAssignment(KtBinaryExpression expression) {
    return OPERATORS.contains(expression.getOperationToken());
  }

  public static boolean isStep(KtUnaryExpression expression) {
    return STEPS.contains(expression.getOperationToken());
  }

  public static @Nullable Target targetOf(@Nullable KtExpression written) {
    if (written instanceof KtDotQualifiedExpression dotted
        && dotted.getReceiverExpression() instanceof KtThisExpression self) {
      return named(dotted.getSelectorExpression(), true, self.getLabelName());
    }
    return named(written, false, null);
  }

  private static @Nullable Target named(
      @Nullable KtExpression written, boolean viaThis, @Nullable String label) {
    String name = nameOf(written);
    return name == null ? null : new Target(name, viaThis, label);
  }
}
