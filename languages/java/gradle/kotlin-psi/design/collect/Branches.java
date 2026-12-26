package nitpicker.kotlinpsi.design.collect;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.function.Consumer;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtWhenCondition;
import org.jetbrains.kotlin.psi.KtWhenEntry;
import org.jetbrains.kotlin.psi.KtWhenExpression;

public final class Branches {
  private final Deque<String> active = new ArrayDeque<>();
  private int conditionals;

  public static boolean conditional(PsiElement element) {
    return element instanceof KtIfExpression || element instanceof KtWhenExpression;
  }

  public @Nullable List<String> active() {
    return active.isEmpty() ? null : new ArrayList<>(active);
  }

  public void visit(PsiElement element, Consumer<@Nullable PsiElement> visitor) {
    int id = conditionals++;
    if (element instanceof KtIfExpression branch) {
      visitor.accept(branch.getCondition());
      arm(id + ":then", branch.getThen(), visitor);
      arm(id + ":else", branch.getElse(), visitor);
    } else {
      entries(id, (KtWhenExpression) element, visitor);
    }
  }

  private void entries(int id, KtWhenExpression choice, Consumer<@Nullable PsiElement> visitor) {
    visitor.accept(choice.getSubjectVariable());
    visitor.accept(choice.getSubjectExpression());
    int index = 0;
    for (KtWhenEntry entry : choice.getEntries()) {
      for (KtWhenCondition condition : entry.getConditions()) {
        visitor.accept(condition);
      }
      arm(id + ":" + index, entry.getExpression(), visitor);
      index++;
    }
  }

  private void arm(
      String marker, @Nullable PsiElement body, Consumer<@Nullable PsiElement> visitor) {
    active.push(marker);
    visitor.accept(body);
    active.pop();
  }
}
