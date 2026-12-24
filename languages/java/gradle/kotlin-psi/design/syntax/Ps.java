package nitpicker.kotlinpsi.design.syntax;

import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtAnnotatedExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpressionWithTypeRHS;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLabeledExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtNullableType;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtPostfixExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtSimpleNameExpression;
import org.jetbrains.kotlin.psi.KtTypeElement;
import org.jetbrains.kotlin.psi.KtTypeReference;

public final class Ps {
  private static final Set<Object> ASSIGNMENTS =
      Set.of(
          KtTokens.EQ,
          KtTokens.PLUSEQ,
          KtTokens.MINUSEQ,
          KtTokens.MULTEQ,
          KtTokens.DIVEQ,
          KtTokens.PERCEQ);
  private static final Pattern WHITESPACE = Pattern.compile("\\s+");

  private Ps() {}

  public static @Nullable KtExpression parens(@Nullable KtExpression expression) {
    KtExpression current = expression;
    while (true) {
      if (current instanceof KtParenthesizedExpression parenthesized) {
        current = parenthesized.getExpression();
      } else if (current instanceof KtAnnotatedExpression annotated) {
        current = annotated.getBaseExpression();
      } else if (current instanceof KtLabeledExpression labeled) {
        current = labeled.getBaseExpression();
      } else {
        return current;
      }
    }
  }

  public static @Nullable KtExpression strip(@Nullable KtExpression expression) {
    KtExpression current = parens(expression);
    while (true) {
      if (current instanceof KtPostfixExpression postfix
          && postfix.getOperationToken() == KtTokens.EXCLEXCL) {
        current = parens(postfix.getBaseExpression());
      } else if (current instanceof KtBinaryExpressionWithTypeRHS cast) {
        current = parens(cast.getLeft());
      } else {
        return current;
      }
    }
  }

  public static @Nullable String name(KtCallExpression call) {
    return call.getCalleeExpression() instanceof KtSimpleNameExpression callee
        ? callee.getReferencedName()
        : null;
  }

  public static boolean assignment(KtBinaryExpression expression) {
    return ASSIGNMENTS.contains(expression.getOperationToken());
  }

  public static boolean declaresFunction(KtBlockExpression block, String name) {
    for (KtExpression statement : block.getStatements()) {
      if (statement instanceof KtNamedFunction function && name.equals(function.getName())) {
        return true;
      }
    }
    return false;
  }

  public static String eraseGenerics(String text) {
    StringBuilder out = new StringBuilder();
    int depth = 0;
    char previous = ' ';
    for (int i = 0; i < text.length(); i++) {
      char c = text.charAt(i);
      if (c == '<') {
        depth++;
      } else if (c == '>' && depth > 0 && previous != '-') {
        depth--;
      } else if (depth == 0) {
        out.append(c);
      }
      previous = c;
    }
    return out.toString();
  }

  public static String typeText(KtTypeReference reference) {
    return eraseGenerics(WHITESPACE.matcher(reference.getText()).replaceAll(""));
  }

  public static String typeText(@Nullable KtTypeReference reference, String missing) {
    return reference == null ? missing : typeText(reference);
  }

  public static @Nullable KtTypeElement typeElement(KtTypeReference reference) {
    KtTypeElement element = reference.getTypeElement();
    while (element instanceof KtNullableType nullable) {
      element = nullable.getInnerType();
    }
    return element;
  }

  public static KtExpression selectorCall(KtCallExpression call) {
    KtQualifiedExpression qualified = qualifiedBy(call);
    return qualified == null ? call : qualified;
  }

  public static @Nullable KtExpression receiverOf(KtCallExpression call) {
    KtQualifiedExpression qualified = qualifiedBy(call);
    return qualified == null ? null : qualified.getReceiverExpression();
  }

  private static @Nullable KtQualifiedExpression qualifiedBy(KtCallExpression call) {
    return call.getParent() instanceof KtQualifiedExpression parent
            && parent.getSelectorExpression() == call
        ? parent
        : null;
  }

  public static @Nullable KtExpression lambdaResult(KtCallExpression call) {
    List<KtLambdaArgument> lambdas = call.getLambdaArguments();
    KtLambdaExpression lambda = lambdas.isEmpty() ? null : lambdas.get(0).getLambdaExpression();
    KtBlockExpression body = lambda == null ? null : lambda.getBodyExpression();
    return body == null ? null : Shapes.lastStatement(body);
  }
}
