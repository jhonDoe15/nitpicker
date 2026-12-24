package nitpicker.kotlinpsi.bodies.calls;

import java.util.function.Predicate;
import java.util.regex.Pattern;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtThrowExpression;
import org.jetbrains.kotlin.psi.KtTryExpression;

public final class Attempts {
  private static final Pattern CLEANUP =
      Pattern.compile(
          "shutdown|close|stop|terminate|dispose|destroy|release|cancel|clean|abort",
          Pattern.CASE_INSENSITIVE);

  private Attempts() {}

  public static boolean caught(PsiElement start) {
    return within(start, attempt -> !attempt.getCatchClauses().isEmpty());
  }

  public static boolean guarded(PsiElement start) {
    return within(start, Attempts::cleansUp);
  }

  private static boolean within(PsiElement start, Predicate<KtTryExpression> accepted) {
    PsiElement child = start;
    PsiElement up = start.getParent();
    while (up != null && !(up instanceof KtDeclarationWithBody)) {
      if (up instanceof KtTryExpression attempt
          && attempt.getTryBlock() == child
          && accepted.test(attempt)) {
        return true;
      }
      child = up;
      up = up.getParent();
    }
    return false;
  }

  private static boolean cleansUp(KtTryExpression attempt) {
    for (KtCatchClause clause : attempt.getCatchClauses()) {
      if (PsiTreeUtil.findChildOfType(clause.getCatchBody(), KtThrowExpression.class) == null
          || callsCleanup(clause.getCatchBody())) {
        return true;
      }
    }
    return attempt.getFinallyBlock() != null && callsCleanup(attempt.getFinallyBlock());
  }

  private static boolean callsCleanup(PsiElement handler) {
    for (KtCallExpression call :
        PsiTreeUtil.collectElementsOfType(handler, KtCallExpression.class)) {
      String name = Shapes.calledName(call);
      if (name != null && CLEANUP.matcher(name).find()) {
        return true;
      }
    }
    return false;
  }
}
