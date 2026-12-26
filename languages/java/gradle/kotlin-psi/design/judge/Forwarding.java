package nitpicker.kotlinpsi.design.judge;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.ValueArgument;

public final class Forwarding {
  private record Body(KtCallExpression call, boolean returned) {}

  private Forwarding() {}

  public static @Nullable Map<String, Object> of(Ctx ctx, Fun function) {
    Body body = function.psi instanceof KtNamedFunction declaration ? bodyOf(declaration) : null;
    Fun target = body == null ? null : ctx.calls.target(body.call());
    if (body == null || target == null || target == function) {
      return null;
    }
    List<Object> arguments = arguments(ctx, function, body.call());
    return arguments == null
        ? null
        : m("target", target.id(), "arguments", arguments, "returned", body.returned());
  }

  private static @Nullable Body bodyOf(KtNamedFunction declaration) {
    if (!(declaration.getBodyExpression() instanceof KtBlockExpression block)) {
      return body(declaration.getBodyExpression(), true);
    }
    List<KtExpression> statements = block.getStatements();
    if (statements.size() != 1) {
      return null;
    }
    KtExpression only = statements.get(0);
    if (only instanceof KtReturnExpression result) {
      return body(result.getReturnedExpression(), true);
    }
    return returnsUnit(declaration) ? body(only, false) : null;
  }

  private static @Nullable Body body(@Nullable KtExpression expression, boolean returned) {
    KtCallExpression call = callOf(Ps.parens(expression));
    return call == null ? null : new Body(call, returned);
  }

  private static boolean returnsUnit(KtNamedFunction declaration) {
    return "Unit".equals(Ps.typeText(declaration.getTypeReference(), "Unit"));
  }

  private static @Nullable KtCallExpression callOf(@Nullable KtExpression expression) {
    if (expression instanceof KtCallExpression call) {
      return call;
    }
    return expression instanceof KtDotQualifiedExpression dot
            && dot.getSelectorExpression() instanceof KtCallExpression call
            && plain(dot.getReceiverExpression())
        ? call
        : null;
  }

  private static @Nullable List<Object> arguments(Ctx ctx, Fun function, KtCallExpression call) {
    List<Object> arguments = new ArrayList<>();
    boolean passes = false;
    for (ValueArgument argument : call.getValueArguments()) {
      if (argument.getArgumentName() != null || argument.getSpreadElement() != null) {
        return null;
      }
      int index = parameter(ctx, function, argument.getArgumentExpression());
      passes |= index >= 0;
      arguments.add(index);
    }
    return arguments.isEmpty() || passes ? arguments : null;
  }

  private static int parameter(Ctx ctx, Fun function, @Nullable KtExpression expression) {
    return Ps.parens(expression) instanceof KtNameReferenceExpression name
        ? function.indexOf(ctx.bindings.bind(name).local())
        : -1;
  }

  private static boolean plain(KtExpression receiver) {
    KtExpression e = Ps.parens(receiver);
    while (e instanceof KtDotQualifiedExpression dot
        && dot.getSelectorExpression() instanceof KtNameReferenceExpression) {
      e = Ps.parens(dot.getReceiverExpression());
    }
    return e instanceof KtThisExpression || e instanceof KtNameReferenceExpression;
  }
}
