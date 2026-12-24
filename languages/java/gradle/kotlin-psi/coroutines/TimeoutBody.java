package nitpicker.kotlinpsi.coroutines;

import static nitpicker.kotlinpsi.syntax.Psi.childrenReversed;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtWhileExpressionBase;

final class TimeoutBody {
  private final List<KtCallExpression> calls = new ArrayList<>();
  private final Set<String> references = new TreeSet<>();
  private int whileLoops;
  private int opaqueLoops;

  TimeoutBody(PsiElement start) {
    Deque<PsiElement> pending = new ArrayDeque<>(List.of(start));
    while (!pending.isEmpty()) {
      PsiElement element = pending.pop();
      if (!(element instanceof KtNamedFunction || element instanceof KtClassOrObject)) {
        add(element);
        childrenReversed(element).forEach(pending::push);
      }
    }
  }

  List<KtCallExpression> calls() {
    return calls;
  }

  List<String> references() {
    return new ArrayList<>(references);
  }

  int whileLoops() {
    return whileLoops;
  }

  int opaqueLoops() {
    return opaqueLoops;
  }

  private void add(PsiElement element) {
    if (element instanceof KtCallExpression call && nameOf(call.getCalleeExpression()) != null) {
      calls.add(call);
    } else if (element instanceof KtNameReferenceExpression name
        && !(name.getParent() instanceof KtCallExpression)) {
      references.add(name.getReferencedName());
    } else if (element instanceof KtWhileExpressionBase) {
      whileLoops++;
    } else if (element instanceof KtForExpression loop && !isRange(loop.getLoopRange())) {
      opaqueLoops++;
    }
  }

  private static boolean isRange(@Nullable KtExpression range) {
    if (range instanceof KtBinaryExpression binary) {
      return InlineScopes.isRange(binary);
    }
    return range instanceof KtDotQualifiedExpression dotted
        && "indices".equals(nameOf(dotted.getSelectorExpression()));
  }
}
