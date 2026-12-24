package nitpicker.kotlinpsi.catches;

import java.util.List;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtAnnotatedExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtBreakExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtContinueExpression;
import org.jetbrains.kotlin.psi.KtDoWhileExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtExpressionWithLabel;
import org.jetbrains.kotlin.psi.KtFinallySection;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtLabeledExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtLoopExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtObjectLiteralExpression;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtSafeQualifiedExpression;
import org.jetbrains.kotlin.psi.KtThrowExpression;
import org.jetbrains.kotlin.psi.KtTryExpression;
import org.jetbrains.kotlin.psi.KtWhenEntry;
import org.jetbrains.kotlin.psi.KtWhenExpression;

final class Handler {
  private static final List<Class<? extends PsiElement>> RUNS_LATER =
      List.of(
          KtLambdaExpression.class,
          KtNamedFunction.class,
          KtObjectLiteralExpression.class,
          KtClassOrObject.class);
  private static final List<Class<? extends PsiElement>> STEERS =
      List.of(
          KtThrowExpression.class,
          KtDoWhileExpression.class,
          KtIfExpression.class,
          KtWhenExpression.class,
          KtTryExpression.class);

  private final Handling handling;
  private final Guards guards;
  private int loops;
  private int lambdas;

  Handler(Handling handling, Guards guards) {
    this.handling = handling;
    this.guards = guards;
  }

  boolean completes(KtCatchClause clause, @Nullable KtFinallySection last) {
    Flow body = flow(clause.getCatchBody());
    Flow after = last == null ? Flow.FALLS : flow(last.getFinalExpression());
    return after.falls ? body.completes() : after.leaves;
  }

  private Flow flow(@Nullable PsiElement element) {
    if (element == null) {
      return Flow.FALLS;
    }
    if (element instanceof KtThrowExpression) {
      return Flow.STOPS;
    }
    if (element instanceof KtParenthesizedExpression parenthesized) {
      return flow(parenthesized.getExpression());
    }
    if (element instanceof KtLabeledExpression labeled) {
      return flow(labeled.getBaseExpression());
    }
    if (element instanceof KtAnnotatedExpression annotated) {
      return flow(annotated.getBaseExpression());
    }
    return element instanceof KtLoopExpression loop ? loop(loop) : steered(element);
  }

  private Flow loop(KtLoopExpression loop) {
    if (!(loop instanceof KtDoWhileExpression)) {
      return new Flow(true, returns(loop));
    }
    loops++;
    Flow body = flow(loop.getBody());
    loops--;
    return body.completes() ? new Flow(true, body.leaves) : Flow.STOPS;
  }

  private Flow steered(PsiElement element) {
    if (element instanceof KtBlockExpression block) {
      return block(block);
    }
    if (element instanceof KtIfExpression branch) {
      return branch(branch);
    }
    if (element instanceof KtWhenExpression choice) {
      return branch(choice);
    }
    return element instanceof KtTryExpression attempt ? attempt(attempt) : leaf(element);
  }

  private Flow invoked(KtLambdaExpression lambda) {
    lambdas++;
    Flow flow = flow(lambda.getBodyExpression());
    lambdas--;
    return flow;
  }

  private Flow leaf(PsiElement element) {
    if (element instanceof KtCallExpression call) {
      KtLambdaExpression once = Handling.onceLambda(call);
      if (once != null) {
        Flow inner = invoked(once);
        return handling.stops(call) ? Flow.STOPS : inner;
      }
    }
    return runs(element) ? Flow.STOPS : jump(element);
  }

  private Flow jump(PsiElement element) {
    if (element instanceof KtReturnExpression returned) {
      return lambdas > 0 && returned.getLabelName() != null ? Flow.FALLS : Flow.LEAVES;
    }
    if (element instanceof KtBreakExpression || element instanceof KtContinueExpression) {
      boolean local = loops > 0 && ((KtExpressionWithLabel) element).getLabelName() == null;
      return local ? Flow.FALLS : Flow.LEAVES;
    }
    return new Flow(true, returns(element));
  }

  private boolean runs(PsiElement element) {
    if (later(element)) {
      return false;
    }
    if (isOne(STEERS, element)) {
      return !flow(element).completes();
    }
    if (element instanceof KtCallExpression call && stops(call)) {
      return true;
    }
    if (element instanceof KtBinaryExpression binary && conditional(binary)) {
      return runs(binary.getLeft());
    }
    return element instanceof KtSafeQualifiedExpression safe
        ? runs(safe.getReceiverExpression())
        : runsChild(element);
  }

  private boolean runsChild(PsiElement element) {
    for (PsiElement child : element.getChildren()) {
      if (runs(child)) {
        return true;
      }
    }
    return false;
  }

  private static boolean later(PsiElement element) {
    return isOne(RUNS_LATER, element)
        || (element instanceof KtLoopExpression && !(element instanceof KtDoWhileExpression));
  }

  private static boolean isOne(List<Class<? extends PsiElement>> types, PsiElement element) {
    return types.stream().anyMatch(type -> type.isInstance(element));
  }

  private boolean stops(KtCallExpression call) {
    KtLambdaExpression once = Handling.onceLambda(call);
    return handling.stops(call) || (once != null && !invoked(once).completes());
  }

  private static boolean conditional(KtBinaryExpression expression) {
    return Shapes.isOperation(expression, KtTokens.ANDAND)
        || Shapes.isOperation(expression, KtTokens.OROR)
        || Shapes.isOperation(expression, KtTokens.ELVIS);
  }

  private static boolean returns(PsiElement element) {
    for (KtReturnExpression found :
        PsiTreeUtil.findChildrenOfType(element, KtReturnExpression.class)) {
      if (PsiTreeUtil.getParentOfType(found, KtLambdaExpression.class, true, element.getClass())
          == null) {
        return true;
      }
    }
    return false;
  }

  private Flow block(KtBlockExpression block) {
    boolean leaves = false;
    for (KtExpression statement : block.getStatements()) {
      Flow flow = flow(statement);
      leaves |= flow.leaves;
      if (!flow.falls) {
        return new Flow(false, leaves);
      }
    }
    return new Flow(true, leaves);
  }

  private Flow branch(KtIfExpression expression) {
    if (runs(expression.getCondition())) {
      return Flow.STOPS;
    }
    Flow then = flow(expression.getThen());
    Flow otherwise = flow(expression.getElse());
    boolean bothComplete = then.completes() && otherwise.completes();
    return !bothComplete && guards.in(expression.getCondition()) ? Flow.STOPS : then.or(otherwise);
  }

  private Flow branch(KtWhenExpression expression) {
    KtExpression subject = expression.getSubjectExpression();
    if (subject != null && runs(subject)) {
      return Flow.STOPS;
    }
    Flow all = expression.getElseExpression() == null ? Flow.FALLS : Flow.STOPS;
    boolean stops = false;
    for (KtWhenEntry entry : expression.getEntries()) {
      Flow flow = flow(entry.getExpression());
      stops |= !flow.completes();
      all = all.or(flow);
    }
    return stops && guards.in(expression) ? Flow.STOPS : all;
  }

  private Flow attempt(KtTryExpression expression) {
    Flow all = flow(expression.getTryBlock());
    for (KtCatchClause clause : expression.getCatchClauses()) {
      all = all.or(flow(clause.getCatchBody()));
    }
    KtFinallySection last = expression.getFinallyBlock();
    if (last == null) {
      return all;
    }
    Flow after = flow(last.getFinalExpression());
    return after.falls ? all : new Flow(false, after.leaves);
  }
}
