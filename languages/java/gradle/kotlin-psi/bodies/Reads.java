package nitpicker.kotlinpsi.bodies;

import static nitpicker.kotlinpsi.syntax.Psi.argument;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import nitpicker.kotlinpsi.bodies.reads.ReadWalk;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLabeledExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.ValueArgument;

public final class Reads {
  private record Pending(KtLambdaExpression lambda, Map<String, Object> read) {}

  private final boolean active;
  private final Map<KtLambdaExpression, Frame> lambdas = new HashMap<>();
  private final List<Pending> pending = new ArrayList<>();

  public Reads(boolean active) {
    this.active = active;
  }

  public void enter(KtLambdaExpression lambda, Frame frame) {
    lambdas.put(lambda, frame);
  }

  public @Nullable List<Object> of(@Nullable PsiElement root) {
    List<Object> found =
        active && root != null
            ? ReadWalk.of(root, (lambda, read) -> pending.add(new Pending(lambda, read)))
            : List.of();
    return found.isEmpty() ? null : found;
  }

  void resolve(Function<@Nullable Frame, @Nullable Integer> ids) {
    for (Pending open : pending) {
      open.read().put("lambda", ids.apply(lambdas.get(open.lambda())));
    }
  }

  static @Nullable KtExpression sourceOf(KtLambdaExpression lambda) {
    KtCallExpression call = Shapes.hostOf(lambda);
    if (call == null) {
      return null;
    }
    KtExpression first = call.getValueArguments().get(0).getArgumentExpression();
    return "with".equals(Shapes.calledName(call)) && !(first instanceof KtLambdaExpression)
        ? first
        : receiverOf(call);
  }

  @Nullable
  Frame labeled(KtReturnExpression returned, String label) {
    PsiElement up = returned.getParent();
    while (up != null && !(up instanceof KtNamedFunction)) {
      if (up instanceof KtLambdaExpression lambda && label.equals(labelOf(lambda))) {
        return lambdas.get(lambda);
      }
      up = up.getParent();
    }
    return null;
  }

  private static @Nullable String labelOf(KtLambdaExpression lambda) {
    return lambda.getParent() instanceof KtLabeledExpression labeled
        ? labeled.getLabelName()
        : Shapes.calledName(Shapes.hostOf(lambda));
  }

  List<Object> arguments(KtCallExpression call) {
    List<Object> list = new ArrayList<>();
    for (ValueArgument value : call.getValueArguments()) {
      Map<String, Object> entry = argument(value);
      KtExpression expression = value.getArgumentExpression();
      if (!(expression instanceof KtLambdaExpression)) {
        entry.put("reads", of(expression));
      }
      list.add(entry);
    }
    return list;
  }
}
