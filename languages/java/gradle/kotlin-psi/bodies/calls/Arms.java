package nitpicker.kotlinpsi.bodies.calls;

import java.util.ArrayList;
import java.util.List;
import java.util.function.IntUnaryOperator;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtThrowExpression;
import org.jetbrains.kotlin.psi.KtTryExpression;
import org.jetbrains.kotlin.psi.KtWhenEntry;
import org.jetbrains.kotlin.psi.KtWhenExpression;

public final class Arms {
  private static final int NONE = -1;
  private static final int THEN = 0;
  private static final int ELSE = 1;

  private Arms() {}

  public static @Nullable List<Object> of(PsiElement start, IntUnaryOperator lineAt) {
    List<Object> arms = new ArrayList<>();
    PsiElement child = start;
    PsiElement up = start.getParent();
    while (!ownsBody(up)) {
      int arm = armOf(up, child, start);
      if (arm != NONE) {
        arms.add(up.getTextOffset() + ":" + arm + end(up, arm, lineAt));
      }
      child = up;
      up = up.getParent();
    }
    return arms.isEmpty() ? null : arms;
  }

  private static boolean ownsBody(PsiElement element) {
    return (element instanceof KtDeclarationWithBody && !(element instanceof KtFunctionLiteral))
        || element instanceof KtClassOrObject
        || element instanceof KtFile;
  }

  private static int armOf(PsiElement up, PsiElement child, PsiElement start) {
    if (up instanceof KtIfExpression branching) {
      return armOf(branching, start);
    }
    if (up instanceof KtWhenExpression choice && child instanceof KtWhenEntry entry) {
      return inside(entry.getExpression(), start) ? choice.getEntries().indexOf(entry) : NONE;
    }
    return up instanceof KtTryExpression attempt ? armOf(attempt, child) : NONE;
  }

  private static int armOf(KtIfExpression branching, PsiElement start) {
    if (inside(branching.getThen(), start)) {
      return THEN;
    }
    return inside(branching.getElse(), start) ? ELSE : NONE;
  }

  private static int armOf(KtTryExpression attempt, PsiElement child) {
    if (child == attempt.getTryBlock()) {
      return 0;
    }
    return child instanceof KtCatchClause clause
        ? attempt.getCatchClauses().indexOf(clause) + 1
        : NONE;
  }

  private static boolean inside(@Nullable PsiElement container, PsiElement start) {
    return container != null && PsiTreeUtil.isAncestor(container, start, false);
  }

  private static String end(PsiElement up, int arm, IntUnaryOperator lineAt) {
    return up instanceof KtIfExpression branching
            && leaves(arm == THEN ? branching.getThen() : branching.getElse())
        ? ":" + lineAt.applyAsInt(up.getTextRange().getEndOffset() - 1)
        : "";
  }

  private static boolean leaves(@Nullable KtExpression branch) {
    KtExpression last =
        branch instanceof KtBlockExpression block ? Shapes.lastStatement(block) : branch;
    return last instanceof KtReturnExpression || last instanceof KtThrowExpression;
  }
}
