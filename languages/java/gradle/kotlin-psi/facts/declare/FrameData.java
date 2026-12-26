package nitpicker.kotlinpsi.facts.declare;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;
import nitpicker.kotlinpsi.facts.predicates.SizeGuards;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDestructuringDeclaration;
import org.jetbrains.kotlin.psi.KtDestructuringDeclarationEntry;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtLoopExpression;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtValueArgument;
import org.jetbrains.kotlin.psi.KtWhileExpressionBase;

public final class FrameData {
  private static final Pattern CLOCK =
      Pattern.compile(
          "nanoTime|currentTimeMillis|Instant\\.now|markNow|elapsedNow|TimeSource|Clock\\b|measureTime");
  private static final Pattern RANGE =
      Pattern.compile("\\.\\.|\\buntil\\b|\\bdownTo\\b|\\bstep\\b|\\.indices\\b");

  private FrameData() {}

  public static Map<String, Object> lambdaData(KtLambdaExpression lambda, FileContext context) {
    Map<String, Object> data = m("k", Frames.LAMBDA);
    data.putAll(hostData(lambda));
    data.put("line", context.nameLine(lambda));
    data.put("params", parameters(lambda.getValueParameters()));
    data.put("checked", SizeGuards.checkedAt(lambda));
    return data;
  }

  public static Map<String, Object> loopData(KtLoopExpression loop) {
    boolean clock = CLOCK.matcher(loop.getText()).find();
    if (!(loop instanceof KtForExpression each)) {
      KtExpression condition = ((KtWhileExpressionBase) loop).getCondition();
      return m("k", "loop", "condition", clip(condition), "clock", clock);
    }
    KtExpression range = each.getLoopRange();
    return m(
        "k",
        RANGE.matcher(range.getText()).find() ? "loop" : "foreach",
        "condition",
        "for",
        "clock",
        clock,
        "params",
        parameters(List.of(each.getLoopParameter())),
        "range",
        clip(range),
        "checked",
        SizeGuards.checkedAt(loop));
  }

  static Map<String, Object> hostData(KtExpression expression) {
    KtCallExpression call = Invocations.around(expression);
    if (call == null) {
      return m("host", infixHost(expression), "qualifier", null, "argument", null);
    }
    return m(
        "host",
        Invocations.calleeName(call),
        "qualifier",
        clip(Psi.receiverOf(call)),
        "argument",
        firstArgument(call));
  }

  private static @Nullable String infixHost(KtExpression expression) {
    return Trees.outermost(expression).getParent() instanceof KtBinaryExpression infix
            && infix.getOperationToken() == KtTokens.IDENTIFIER
        ? infix.getOperationReference().getReferencedName()
        : null;
  }

  private static @Nullable String firstArgument(KtCallExpression call) {
    KtValueArgument first = call.getValueArguments().get(0);
    boolean lambda =
        first instanceof KtLambdaArgument
            || first.getArgumentExpression() instanceof KtLambdaExpression;
    return lambda ? null : clip(first.getArgumentExpression());
  }

  private static @Nullable List<Object> parameters(List<KtParameter> declared) {
    List<Object> parameters = new ArrayList<>();
    for (KtParameter parameter : declared) {
      KtDestructuringDeclaration destructuring = parameter.getDestructuringDeclaration();
      if (destructuring == null) {
        parameters.add(m("name", parameter.getName(), "type", clip(parameter.getTypeReference())));
      } else {
        parameters.addAll(components(destructuring));
      }
    }
    return parameters.isEmpty() ? null : parameters;
  }

  private static List<Object> components(KtDestructuringDeclaration destructuring) {
    List<Object> components = new ArrayList<>();
    for (KtDestructuringDeclarationEntry entry : destructuring.getEntries()) {
      components.add(
          m(
              "name",
              entry.getName(),
              "type",
              clip(entry.getTypeReference()),
              "component",
              components.size() + 1));
    }
    return components;
  }
}
