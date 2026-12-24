package nitpicker.kotlinpsi.bodies.scopes;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtContainerNode;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtPrefixExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;

public final class NullTests {
  private static final Set<Object> EQUAL = Set.of(KtTokens.EQEQ, KtTokens.EQEQEQ);
  private static final Set<Object> UNEQUAL = Set.of(KtTokens.EXCLEQ, KtTokens.EXCLEQEQEQ);
  private static final Set<String> OBJECT_METHODS =
      Set.of("equals", "hashCode", "toString", "compareTo");

  private final Places places;
  private final List<Object> tests = new ArrayList<>();

  public NullTests(Places places) {
    this.places = places;
  }

  public void binary(KtBinaryExpression expression, @Nullable Frame frame) {
    Map<String, Object> entry = places.entry(expression, frame);
    Object token = expression.getOperationToken();
    boolean equal = EQUAL.contains(token);
    Map<String, Object> test = null;
    if (token == KtTokens.ELVIS) {
      test = fallback(expression);
    } else if (equal || UNEQUAL.contains(token)) {
      test = comparison(expression, equal);
    }
    if (test != null && !inObjectMethod(expression)) {
      entry.putAll(test);
      tests.add(entry);
    }
  }

  private static Map<String, Object> fallback(KtBinaryExpression elvis) {
    KtExpression left = KtPsiUtil.safeDeparenthesize(elvis.getLeft());
    KtExpression subject =
        left instanceof KtBinaryExpression inner && Shapes.isOperation(inner, KtTokens.ELVIS)
            ? KtPsiUtil.safeDeparenthesize(inner.getRight())
            : left;
    KtExpression right = KtPsiUtil.safeDeparenthesize(elvis.getRight());
    return m("operator", "?:", "subject", clip(subject), "fallback", clip(right));
  }

  private static @Nullable Map<String, Object> comparison(
      KtBinaryExpression expression, boolean equal) {
    KtExpression subject = comparedWithNull(expression);
    if (subject == null || nullSafe(expression, equal)) {
      return null;
    }
    return m(
        "operator",
        equal ? "==" : "!=",
        "subject",
        clip(subject),
        "condition",
        clip(conditionOf(expression)));
  }

  private static @Nullable KtExpression comparedWithNull(KtBinaryExpression expression) {
    KtExpression left = KtPsiUtil.safeDeparenthesize(expression.getLeft());
    KtExpression right = KtPsiUtil.safeDeparenthesize(expression.getRight());
    if (Shapes.isNullLiteral(right)) {
      return left;
    }
    return Shapes.isNullLiteral(left) ? right : null;
  }

  private static boolean inObjectMethod(KtExpression expression) {
    KtNamedFunction function = PsiTreeUtil.getParentOfType(expression, KtNamedFunction.class);
    return function != null
        && function.getName() != null
        && OBJECT_METHODS.contains(function.getName());
  }

  private static boolean nullSafe(KtExpression expression, boolean equal) {
    PsiElement parent = expression.getParent();
    while (parent instanceof KtParenthesizedExpression) {
      parent = parent.getParent();
    }
    if (!(parent instanceof KtContainerNode
        && parent.getParent() instanceof KtIfExpression branch)) {
      return false;
    }
    KtExpression empty = equal ? branch.getThen() : branch.getElse();
    return empty != null && Shapes.isNullLiteral(KtPsiUtil.safeDeparenthesize(empty));
  }

  private static PsiElement conditionOf(KtExpression expression) {
    PsiElement current = expression;
    PsiElement parent = current.getParent();
    while (partOfCondition(parent)) {
      current = parent;
      parent = current.getParent();
    }
    return current;
  }

  private static boolean partOfCondition(PsiElement parent) {
    return parent instanceof KtParenthesizedExpression
        || Shapes.isOperation(parent, KtTokens.ANDAND)
        || Shapes.isOperation(parent, KtTokens.OROR)
        || (parent instanceof KtPrefixExpression prefix
            && prefix.getOperationToken() == KtTokens.EXCL);
  }

  public List<Object> tests() {
    return tests;
  }
}
