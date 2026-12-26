package nitpicker.kotlinpsi.coroutines;

import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;
import static nitpicker.kotlinpsi.syntax.Shapes.callTaking;

import java.util.Set;
import nitpicker.kotlinpsi.coroutines.Contexts.Kind;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtAnnotatedExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLabeledExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.ValueArgument;
import org.jetbrains.kotlin.psi.ValueArgumentName;

final class CoroutineScopes {
  record Scope(
      boolean coroutine, boolean offloaded, @Nullable String owner, @Nullable String function) {
    static Scope none(@Nullable String owner, @Nullable String function) {
      return new Scope(false, false, owner, function);
    }

    Scope none() {
      return none(owner, function);
    }

    Scope running(boolean offloadedHere) {
      return new Scope(true, offloadedHere, owner, function);
    }
  }

  private static final Set<String> TRANSPARENT =
      Set.of(
          "let",
          "run",
          "apply",
          "also",
          "with",
          "takeIf",
          "takeUnless",
          "use",
          "forEach",
          "forEachIndexed",
          "repeat",
          "runCatching",
          "coroutineScope",
          "supervisorScope",
          "withTimeout",
          "withTimeoutOrNull");

  private CoroutineScopes() {}

  static @Nullable KtCallExpression directHostOf(KtLambdaExpression lambda) {
    PsiElement parent = lambda.getParent();
    while (parent instanceof KtLabeledExpression || parent instanceof KtAnnotatedExpression) {
      parent = parent.getParent();
    }
    return callTaking(parent);
  }

  static Scope of(KtLambdaExpression lambda, Scope enclosing, Set<String> flowBuilders) {
    KtCallExpression host = directHostOf(lambda);
    if (host == null) {
      return enclosing.none();
    }
    String name = nameOf(host.getCalleeExpression());
    if (name == null) {
      return enclosing.none();
    }
    KtExpression receiver = receiverOf(host);
    if (runsInPlace(name, receiver)) {
      return enclosing;
    }
    return switch (name) {
      case "withContext" -> switched(host, enclosing);
      case "runInterruptible" -> enclosing.running(true);
      case "launch", "async", "produce", "actor" ->
          switched(host, receiver == null ? enclosing : enclosing.none());
      default ->
          receiver == null && flowBuilders.contains(name)
              ? enclosing.running(InlineScopes.flowsOnOffloaded(host))
              : enclosing.none();
    };
  }

  private static boolean runsInPlace(String name, @Nullable KtExpression receiver) {
    return TRANSPARENT.contains(name) || InlineScopes.isInlineOperator(name, receiver);
  }

  private static Scope switched(KtCallExpression host, Scope unchanged) {
    Kind kind = Contexts.of(contextArgument(host));
    return kind == Kind.NONE ? unchanged : unchanged.running(kind == Kind.OFFLOADED);
  }

  static @Nullable KtExpression contextArgument(KtCallExpression call) {
    for (ValueArgument argument : call.getValueArguments()) {
      if (!(argument instanceof KtLambdaArgument) && isContext(argument.getArgumentName())) {
        KtExpression expression = argument.getArgumentExpression();
        return expression instanceof KtLambdaExpression ? null : expression;
      }
    }
    return null;
  }

  private static boolean isContext(@Nullable ValueArgumentName label) {
    return label == null || "context".equals(label.getAsName().asString());
  }
}
