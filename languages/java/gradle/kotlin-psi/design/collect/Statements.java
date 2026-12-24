package nitpicker.kotlinpsi.design.collect;

import java.util.List;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.*;

public final class Statements {
  private Statements() {}

  public static String placeOf(KtExpression call) {
    if (!(call.getParent() instanceof KtBlockExpression)) {
      return null;
    }
    int index = 0;
    KtExpression statement = call;
    while (true) {
      KtBlockExpression block = (KtBlockExpression) statement.getParent();
      index += sizeBefore(block, statement);
      KtTryExpression attempt = attemptOf(block);
      if (attempt == null || !(attempt.getParent() instanceof KtBlockExpression)) {
        return block.getTextRange().getStartOffset() + ":" + index;
      }
      index += attempt.getTryBlock() == block ? 0 : size(attempt.getTryBlock().getStatements());
      statement = attempt;
    }
  }

  private static KtTryExpression attemptOf(KtBlockExpression block) {
    PsiElement holder = block.getParent();
    if (holder instanceof KtFinallySection) {
      return (KtTryExpression) holder.getParent();
    }
    return holder instanceof KtTryExpression ? (KtTryExpression) holder : null;
  }

  private static int sizeBefore(KtBlockExpression block, KtExpression statement) {
    List<KtExpression> statements = block.getStatements();
    return size(statements.subList(0, statements.indexOf(statement)));
  }

  private static int size(List<KtExpression> statements) {
    int size = 0;
    for (KtExpression statement : statements) {
      size += statement instanceof KtTryExpression ? size((KtTryExpression) statement) : 1;
    }
    return size;
  }

  private static int size(KtTryExpression attempt) {
    KtFinallySection last = attempt.getFinallyBlock();
    int closing = last == null ? 0 : size(last.getFinalExpression().getStatements());
    return size(attempt.getTryBlock().getStatements()) + closing;
  }
}
