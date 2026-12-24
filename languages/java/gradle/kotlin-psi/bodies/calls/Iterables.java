package nitpicker.kotlinpsi.bodies.calls;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtAnnotatedExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtLabeledExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.ValueArgument;

public final class Iterables {
  private static final String NAME = "name";
  private static final String LINKS = "links";

  private Iterables() {}

  public static @Nullable KtExpression sourceOf(PsiElement element) {
    if (element instanceof KtForExpression loop) {
      return loop.getLoopRange();
    }
    PsiElement parent = element.getParent();
    while (parent instanceof KtLabeledExpression || parent instanceof KtAnnotatedExpression) {
      parent = parent.getParent();
    }
    KtCallExpression call = Shapes.callTaking(parent);
    return call == null ? null : receiverOf(call);
  }

  public static Map<String, Object> describe(KtExpression expression) {
    List<Object> links = new ArrayList<>();
    KtExpression current = bare(expression);
    while (current instanceof KtQualifiedExpression qualified) {
      links.add(0, link(qualified.getSelectorExpression()));
      current = bare(qualified.getReceiverExpression());
    }
    if (current instanceof KtCallExpression) {
      links.add(0, link(current));
      return m(LINKS, links);
    }
    Map<String, Object> data = m("root", clip(current), LINKS, links);
    if (current instanceof KtBinaryExpression range) {
      data.put(
          "range",
          m(
              "operator",
              range.getOperationReference().getText(),
              "from",
              clip(range.getLeft()),
              "to",
              clip(range.getRight())));
    }
    return data;
  }

  private static KtExpression bare(KtExpression expression) {
    KtExpression current = expression;
    while (current instanceof KtParenthesizedExpression parenthesized) {
      current = parenthesized.getExpression();
    }
    return current;
  }

  private static Map<String, Object> link(KtExpression selector) {
    if (!(selector instanceof KtCallExpression call)) {
      return m(NAME, nameOf(selector));
    }
    List<Object> values = new ArrayList<>();
    for (ValueArgument argument : call.getValueArguments()) {
      KtExpression value = argument.getArgumentExpression();
      if (!(argument instanceof KtLambdaArgument || value instanceof KtLambdaExpression)) {
        values.add(clip(value));
      }
    }
    return m(NAME, Shapes.calledName(call), "arguments", values);
  }
}
