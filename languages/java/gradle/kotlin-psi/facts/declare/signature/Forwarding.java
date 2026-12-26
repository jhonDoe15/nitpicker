package nitpicker.kotlinpsi.facts.declare.signature;

import static nitpicker.kotlinpsi.syntax.Psi.arguments;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.Map;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtReturnExpression;

public final class Forwarding {
  private Forwarding() {}

  public static @Nullable Map<String, Object> of(KtExpression body) {
    KtExpression value = KtPsiUtil.deparenthesize(valueOf(body));
    KtExpression selected =
        value instanceof KtDotQualifiedExpression dotted ? dotted.getSelectorExpression() : value;
    if (!(selected instanceof KtCallExpression call)) {
      return null;
    }
    String name = Invocations.calleeName(call);
    if (name == null) {
      return null;
    }
    return m(
        "name",
        name,
        "qualifier",
        clip(Psi.receiverOf(call)),
        "typeArguments",
        !call.getTypeArguments().isEmpty(),
        "typeArgumentList",
        clip(call.getTypeArgumentList()),
        "arguments",
        arguments(call));
  }

  private static @Nullable KtExpression valueOf(KtExpression body) {
    KtExpression only = Trees.soleStatement(body);
    return body instanceof KtBlockExpression && only instanceof KtReturnExpression end
        ? end.getReturnedExpression()
        : only;
  }
}
