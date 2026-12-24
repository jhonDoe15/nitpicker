package nitpicker.kotlinpsi.facts.predicates;

import static nitpicker.kotlinpsi.syntax.Psi.textOf;

import java.util.ArrayList;
import java.util.List;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtConstantExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtWhenCondition;
import org.jetbrains.kotlin.psi.KtWhenConditionWithExpression;
import org.jetbrains.kotlin.psi.KtWhenEntry;
import org.jetbrains.kotlin.psi.KtWhenExpression;

record BooleanTable(boolean returned, List<Object> elements) {
  private enum Outcome {
    TRUE,
    FALSE,
    OTHER
  }

  static @Nullable BooleanTable of(KtWhenExpression expression) {
    List<KtWhenEntry> entries = expression.getEntries();
    if (expression.getSubjectExpression() == null
        || expression.getSubjectVariable() != null
        || entries.isEmpty()) {
      return null;
    }
    int last = entries.size() - 1;
    KtWhenEntry fallback = entries.get(last);
    boolean returned = single(fallback) instanceof KtReturnExpression;
    Outcome otherwise = outcome(fallback, returned);
    if (!fallback.isElse() || otherwise == Outcome.OTHER) {
      return null;
    }
    Outcome matched = otherwise == Outcome.TRUE ? Outcome.FALSE : Outcome.TRUE;
    return listing(entries.subList(0, last), returned, matched);
  }

  private static @Nullable BooleanTable listing(
      List<KtWhenEntry> entries, boolean returned, Outcome matched) {
    List<Object> elements = new ArrayList<>();
    for (KtWhenEntry entry : entries) {
      List<Object> listed = conditions(entry);
      if (listed.isEmpty() || outcome(entry, returned) != matched) {
        return null;
      }
      elements.addAll(listed);
    }
    return new BooleanTable(returned, elements);
  }

  private static List<Object> conditions(KtWhenEntry entry) {
    List<Object> elements = new ArrayList<>();
    for (KtWhenCondition condition : entry.getConditions()) {
      if (!(condition instanceof KtWhenConditionWithExpression value)) {
        return List.of();
      }
      elements.add(textOf(value.getExpression()));
    }
    return elements;
  }

  private static KtExpression single(KtWhenEntry entry) {
    KtExpression plain = KtPsiUtil.safeDeparenthesize(entry.getExpression());
    return plain instanceof KtBlockExpression block && block.getStatements().size() == 1
        ? KtPsiUtil.safeDeparenthesize(block.getStatements().get(0))
        : plain;
  }

  private static Outcome outcome(KtWhenEntry entry, boolean returned) {
    KtExpression single = single(entry);
    if (!returned) {
      return constant(single);
    }
    return single instanceof KtReturnExpression end && end.getLabeledExpression() == null
        ? constant(KtPsiUtil.deparenthesize(end.getReturnedExpression()))
        : Outcome.OTHER;
  }

  private static Outcome constant(@Nullable KtExpression expression) {
    if (!(expression instanceof KtConstantExpression)) {
      return Outcome.OTHER;
    }
    return switch (expression.getText()) {
      case "true" -> Outcome.TRUE;
      case "false" -> Outcome.FALSE;
      default -> Outcome.OTHER;
    };
  }
}
