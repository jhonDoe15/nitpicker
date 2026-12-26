package nitpicker.kotlinpsi.catches;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.function.IntUnaryOperator;
import nitpicker.kotlinpsi.bodies.Throwing;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtFinallySection;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtTryExpression;

public final class Catches {
  private final IntUnaryOperator lineOf;
  private final Throwing throwing;

  public Catches(IntUnaryOperator lineOf, Throwing throwing) {
    this.lineOf = lineOf;
    this.throwing = throwing;
  }

  public List<Object> completing(KtTryExpression attempt, @Nullable String symbol) {
    List<Object> found = new ArrayList<>();
    KtFinallySection last = attempt.getFinallyBlock();
    for (KtCatchClause clause : attempt.getCatchClauses()) {
      KtParameter parameter = clause.getCatchParameter();
      String name = parameter.getName();
      boolean cancellation =
          Coroutines.suspending(clause) && handler(name, true).completes(clause, last);
      boolean interrupt = handler(name, false).completes(clause, last);
      if (cancellation || interrupt) {
        found.add(
            m(
                "line",
                lineOf.applyAsInt(clause.getTextOffset()),
                "symbol",
                symbol,
                "type",
                clip(parameter.getTypeReference()),
                "name",
                name,
                "cancellation",
                cancellation,
                "interrupt",
                interrupt));
      }
    }
    return found;
  }

  private Handler handler(String caught, boolean cancellation) {
    return new Handler(
        new Handling(caught, cancellation, throwing), new Guards(caught, cancellation));
  }
}
