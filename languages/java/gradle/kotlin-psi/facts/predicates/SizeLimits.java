package nitpicker.kotlinpsi.facts.predicates;

import java.util.regex.Pattern;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtConstantExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;

final class SizeLimits {
  private static final long MOST_AT_ONCE = 100;
  private static final Pattern MEASURE =
      Pattern.compile("(?:this\\.)?([\\p{L}_][\\p{L}\\p{N}_]*)\\??\\.(?:size|length|count\\(\\))");
  private static final Pattern MEASURED = Pattern.compile("\\.(?:size|length)\\b|\\.count\\(");

  private SizeLimits() {}

  static @Nullable String rejected(KtExpression condition) {
    return bounded(condition, true);
  }

  static @Nullable String required(KtExpression condition) {
    return bounded(condition, false);
  }

  private static @Nullable String bounded(KtExpression condition, boolean rejects) {
    if (!(condition instanceof KtBinaryExpression comparison)) {
      return null;
    }
    Object token = comparison.getOperationToken();
    boolean greater = token == KtTokens.GT || token == KtTokens.GTEQ;
    if (!greater && token != KtTokens.LT && token != KtTokens.LTEQ) {
      return null;
    }
    boolean measuredLeft = greater == rejects;
    KtExpression measured = measuredLeft ? comparison.getLeft() : comparison.getRight();
    KtExpression limit = measuredLeft ? comparison.getRight() : comparison.getLeft();
    if (measured == null || limit == null) {
      return null;
    }
    boolean inclusive = token == KtTokens.GTEQ || token == KtTokens.LTEQ;
    long most = MOST_AT_ONCE + (rejects == inclusive ? 1 : 0);
    var owner = MEASURE.matcher(measured.getText());
    return owner.matches() && allows(KtPsiUtil.safeDeparenthesize(limit), most) ? owner.group(1) : null;
  }

  private static boolean allows(KtExpression limit, long most) {
    if (MEASURED.matcher(limit.getText()).find()) {
      return false;
    }
    if (limit instanceof KtConstantExpression) {
      return within(limit, most);
    }
    if (!isNamedOrCalled(limit) || limit.getText().endsWith("MAX_VALUE")) {
      return false;
    }
    String name = limit.getText().substring(limit.getText().lastIndexOf('.') + 1);
    return PsiTreeUtil.findChildrenOfType(limit.getContainingFile(), KtProperty.class).stream()
        .filter(property -> name.equals(property.getName()) && property.getInitializer() != null)
        .map(property -> KtPsiUtil.safeDeparenthesize(property.getInitializer()))
        .allMatch(value -> within(value, most) || isUnreadable(value));
  }

  private static boolean isNamedOrCalled(KtExpression expression) {
    return expression instanceof KtNameReferenceExpression
        || expression instanceof KtQualifiedExpression
        || expression instanceof KtCallExpression;
  }

  private static boolean isUnreadable(KtExpression value) {
    return (value instanceof KtQualifiedExpression || value instanceof KtCallExpression)
        && !MEASURED.matcher(value.getText()).find()
        && !value.getText().endsWith("MAX_VALUE");
  }

  private static boolean within(KtExpression value, long most) {
    if (!(value instanceof KtConstantExpression)) {
      return false;
    }
    try {
      long number = Long.decode(value.getText().replace("_", "").replace("L", ""));
      return number > 1 && number <= most;
    } catch (NumberFormatException notWhole) {
      return false;
    }
  }
}
