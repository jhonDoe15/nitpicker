package nitpicker.kotlinpsi.bodies;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.bodies.reads.Texts;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpressionWithTypeRHS;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtPostfixExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;

public final class Initializers {
  private Initializers() {}

  public static @Nullable String callee(KtProperty property) {
    return callee(property.getInitializer());
  }

  static @Nullable String callee(@Nullable KtExpression initializer) {
    return Shapes.calledName(Shapes.selected(initializer));
  }

  public static @Nullable String argument(KtProperty property) {
    if (!(Shapes.selected(property.getInitializer()) instanceof KtCallExpression call)) {
      return null;
    }
    List<KtValueArgument> arguments = call.getValueArguments();
    return arguments.size() == 1 ? clip(arguments.get(0).getArgumentExpression()) : null;
  }

  public static @Nullable Boolean spreads(KtProperty property) {
    boolean spread =
        Shapes.selected(property.getInitializer()) instanceof KtCallExpression call
            && call.getValueArguments().stream().anyMatch(argument -> argument.getSpreadElement() != null);
    return spread ? Boolean.TRUE : null;
  }

  public static @Nullable KtExpression lazyValue(KtProperty property) {
    for (KtLambdaArgument argument : lazyArguments(property)) {
      KtExpression value = lastStatement(argument);
      if (value != null) {
        return value;
      }
    }
    return null;
  }

  private static List<KtLambdaArgument> lazyArguments(KtProperty property) {
    return property.getDelegateExpression() instanceof KtCallExpression delegate
            && "lazy".equals(Shapes.calledName(delegate))
        ? delegate.getLambdaArguments()
        : List.of();
  }

  private static @Nullable KtExpression lastStatement(KtLambdaArgument argument) {
    return Shapes.lastStatement(argument.getLambdaExpression().getBodyExpression());
  }

  public static @Nullable String qualifier(@Nullable KtExpression initializer) {
    return initializer instanceof KtDotQualifiedExpression qualified
            && qualified.getSelectorExpression() instanceof KtNameReferenceExpression
        ? clip(qualified.getReceiverExpression())
        : null;
  }

  public static @Nullable String typeArguments(@Nullable KtExpression initializer) {
    return Shapes.selected(initializer) instanceof KtCallExpression call
        ? clip(call.getTypeArgumentList())
        : null;
  }

  static @Nullable String alias(KtProperty property) {
    KtExpression value = property.getInitializer();
    while (value instanceof KtDotQualifiedExpression qualified
        && qualified.getSelectorExpression() instanceof KtNameReferenceExpression) {
      value = qualified.getReceiverExpression();
    }
    return value instanceof KtNameReferenceExpression || value instanceof KtThisExpression
        ? clip(property.getInitializer())
        : null;
  }

  public static @Nullable Object literal(KtProperty property) {
    return Texts.isLiteral(property.getInitializer()) ? true : null;
  }

  public static @Nullable String literalText(KtProperty property) {
    return Texts.isLiteral(property.getInitializer()) ? clip(property.getInitializer()) : null;
  }

  public static @Nullable KtExpression valueOf(KtProperty property) {
    List<KtLambdaArgument> lazy = lazyArguments(property);
    return lazy.isEmpty() ? property.getInitializer() : lastStatement(lazy.get(0));
  }

  public static @Nullable Map<String, Object> origin(@Nullable KtExpression value) {
    KtExpression top = unwrap(value);
    KtExpression left = top;
    KtExpression selected = null;
    while (left instanceof KtQualifiedExpression qualified) {
      selected = qualified.getSelectorExpression();
      left = unwrap(qualified.getReceiverExpression());
    }
    String root = left instanceof KtThisExpression ? nameOf(selected) : Shapes.nameOrCallee(left);
    return root == null ? null : m("root", root, "call", callee(top));
  }

  private static @Nullable KtExpression unwrap(@Nullable KtExpression value) {
    return value == null ? null : Shapes.furthest(value, Initializers::wrapped);
  }

  private static @Nullable KtExpression wrapped(KtExpression value) {
    if (value instanceof KtParenthesizedExpression parenthesized) {
      return parenthesized.getExpression();
    }
    if (value instanceof KtPostfixExpression postfix) {
      return postfix.getBaseExpression();
    }
    if (value instanceof KtBinaryExpressionWithTypeRHS cast) {
      return cast.getLeft();
    }
    return value instanceof KtBinaryExpression elvis && elvis.getOperationToken() == KtTokens.ELVIS
        ? elvis.getLeft()
        : null;
  }
}
