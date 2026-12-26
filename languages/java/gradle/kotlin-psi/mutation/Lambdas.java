package nitpicker.kotlinpsi.mutation;

import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Shapes.callTaking;
import static nitpicker.kotlinpsi.syntax.Shapes.furthest;
import static nitpicker.kotlinpsi.syntax.Shapes.isOperation;
import static nitpicker.kotlinpsi.syntax.Shapes.lastStatement;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtContainerNodeForControlStructureBody;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtLoopExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtTryExpression;
import org.jetbrains.kotlin.psi.KtWhenEntry;

final class Lambdas {
  final List<Object> entries = new ArrayList<>();
  private final Spans spans;
  private final Map<String, Boolean> unitCallees;

  Lambdas(Spans spans, Map<String, Boolean> unitCallees) {
    this.spans = spans;
    this.unitCallees = unitCallees;
  }

  void add(KtLambdaExpression lambda) {
    KtCallExpression call = callTaking(lambda.getParent());
    String callee = call == null ? null : call.getCalleeExpression().getText();
    Boolean takesUnit = callee == null ? null : unitCallees.get(callee);
    entries.add(
        m(
            "start", spans.firstLine(lambda),
            "end", spans.lastLine(lambda),
            "valueLines", valueLines(lambda),
            "returnLines", returnLines(lambda),
            "callee", callee,
            "discarded", call != null && isDiscarded(call),
            "projectCallee", takesUnit != null,
            "unitCallee", Boolean.TRUE.equals(takesUnit)));
  }

  private List<Integer> valueLines(KtLambdaExpression lambda) {
    KtExpression last = lastStatement(lambda.getBodyExpression());
    return last != null && producesValue(last)
        ? List.of(spans.startLine(last), spans.endLine(last))
        : List.of();
  }

  private static boolean producesValue(KtExpression last) {
    return !(last instanceof KtDeclaration
        || last instanceof KtLoopExpression
        || isOperation(last, KtTokens.EQ));
  }

  private Set<Integer> returnLines(KtLambdaExpression lambda) {
    Set<Integer> lines = new TreeSet<>();
    for (KtReturnExpression expression :
        PsiTreeUtil.findChildrenOfType(lambda, KtReturnExpression.class)) {
      if (expression.getLabelQualifier() != null) {
        lines.add(spans.startLine(expression));
        lines.add(spans.endLine(expression));
      }
    }
    return lines;
  }

  private static boolean isDiscarded(KtCallExpression call) {
    KtExpression chain = furthest(call, Lambdas::chainSelecting);
    KtExpression outermost = furthest(chain, Lambdas::constructYielding);
    PsiElement parent = outermost.getParent();
    if (parent instanceof KtBlockExpression block) {
      return !(block.getParent() instanceof KtFunctionLiteral && lastStatement(block) == outermost);
    }
    return parent instanceof KtContainerNodeForControlStructureBody;
  }

  private static @Nullable KtExpression chainSelecting(KtExpression expression) {
    return expression.getParent() instanceof KtQualifiedExpression chain
            && chain.getSelectorExpression() == expression
        ? chain
        : null;
  }

  private static @Nullable KtExpression constructYielding(KtExpression value) {
    PsiElement holder = value.getParent();
    if (holder instanceof KtBlockExpression block) {
      return lastStatement(block) == value ? constructWithBranch(block.getParent()) : null;
    }
    return constructWithBranch(holder);
  }

  private static @Nullable KtExpression constructWithBranch(PsiElement branch) {
    if (branch instanceof KtTryExpression attempt) {
      return attempt;
    }
    if (branch instanceof KtWhenEntry || branch instanceof KtCatchClause) {
      return (KtExpression) branch.getParent();
    }
    return branch instanceof KtContainerNodeForControlStructureBody
            && branch.getParent() instanceof KtIfExpression choice
        ? choice
        : null;
  }
}
