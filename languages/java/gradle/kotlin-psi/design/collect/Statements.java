package nitpicker.kotlinpsi.design.collect;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.List;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFinallySection;
import org.jetbrains.kotlin.psi.KtTryExpression;

public final class Statements {
  private Statements() {}

  public static @Nullable String placeOf(KtExpression call) {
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
      if (block.getParent() instanceof KtFinallySection) {
        index += size(attempt.getTryBlock().getStatements());
      }
      statement = attempt;
    }
  }

  private static @Nullable KtTryExpression attemptOf(KtBlockExpression block) {
    PsiElement holder = block.getParent();
    if (holder instanceof KtFinallySection) {
      return (KtTryExpression) holder.getParent();
    }
    return holder instanceof KtTryExpression attempt ? attempt : null;
  }

  private static int sizeBefore(KtBlockExpression block, KtExpression statement) {
    List<KtExpression> statements = block.getStatements();
    return size(statements.subList(0, statements.indexOf(statement)));
  }

  private static int size(List<KtExpression> statements) {
    int size = 0;
    Deque<KtExpression> pending = new ArrayDeque<>(statements);
    while (!pending.isEmpty()) {
      if (pending.pop() instanceof KtTryExpression attempt) {
        pending.addAll(attempt.getTryBlock().getStatements());
        KtFinallySection last = attempt.getFinallyBlock();
        pending.addAll(last == null ? List.of() : last.getFinalExpression().getStatements());
      } else {
        size++;
      }
    }
    return size;
  }
}
