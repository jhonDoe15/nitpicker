package nitpicker.kotlinpsi.facts.updates;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtWhenExpression;
import org.jetbrains.kotlin.psi.KtWhileExpression;

final class Steps {
  private static final Set<String> LOCKS = Set.of("withLock", "withPermit");

  private final List<Object> described = new ArrayList<>();

  private Steps() {}

  static List<Object> before(KtBinaryExpression assignment) {
    Steps before = new Steps();
    PsiElement element = assignment;
    while (element != null) {
      element = before.outwards(element);
    }
    return before.described;
  }

  private @Nullable PsiElement outwards(PsiElement element) {
    PsiElement parent = element.getParent();
    if (parent instanceof KtDeclaration) {
      return null;
    }
    if (parent instanceof KtBlockExpression block) {
      return leave(block, element);
    }
    KtExpression header = headerOf(parent);
    if (header != null && header != element) {
      described.add(0, describe(header));
    }
    return parent;
  }

  private @Nullable PsiElement leave(KtBlockExpression block, PsiElement element) {
    List<KtExpression> statements = block.getStatements();
    List<Object> earlier = new ArrayList<>();
    for (KtExpression statement : statements.subList(0, statements.indexOf(element))) {
      earlier.add(describe(statement));
    }
    described.addAll(0, earlier);
    if (!(block.getParent() instanceof KtFunctionLiteral literal)) {
      return block;
    }
    KtCallExpression host = Invocations.around((KtLambdaExpression) literal.getParent());
    if (host == null || !Invocations.calls(host, LOCKS)) {
      return null;
    }
    described.add(0, m("lock", Invocations.calleeName(host)));
    return host;
  }

  private static @Nullable KtExpression headerOf(PsiElement element) {
    if (element instanceof KtIfExpression choice) {
      return choice.getCondition();
    }
    if (element instanceof KtWhileExpression loop) {
      return loop.getCondition();
    }
    if (element instanceof KtForExpression loop) {
      return loop.getLoopRange();
    }
    return element instanceof KtWhenExpression choice ? choice.getSubjectExpression() : null;
  }

  private static Map<String, Object> describe(KtExpression statement) {
    Map<String, Object> step = m();
    KtExpression value = statement;
    if (statement instanceof KtProperty property) {
      step.put("local", property.getName());
      value = property.getInitializer();
    } else if (statement instanceof KtBinaryExpression assignment
        && Writes.assignedName(assignment) != null) {
      step.put("assign", Writes.assignedName(assignment));
      step.put("operator", assignment.getOperationReference().getText());
      value = assignment.getRight();
    }
    step.put("value", ValueScan.of(value).items());
    step.put("writes", Writes.in(statement));
    return step;
  }
}
