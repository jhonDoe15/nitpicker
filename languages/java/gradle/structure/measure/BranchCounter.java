package nitpicker.structure.measure;

import com.sun.source.tree.BlockTree;
import com.sun.source.tree.CaseTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.DefaultCaseLabelTree;
import com.sun.source.tree.ExpressionTree;
import com.sun.source.tree.LambdaExpressionTree;
import com.sun.source.tree.PatternCaseLabelTree;
import com.sun.source.tree.SwitchExpressionTree;
import com.sun.source.tree.SwitchTree;
import com.sun.source.tree.Tree;
import com.sun.source.util.TreeScanner;
import java.util.List;

final class BranchCounter extends TreeScanner<Void, Void> {
  private int branches;

  int branches() {
    return branches;
  }

  @Override
  public Void scan(Tree tree, Void unused) {
    if (tree == null || tree instanceof ClassTree || tree instanceof LambdaExpressionTree) {
      return null;
    }
    if (isBranch(tree)) {
      branches += 1;
    }
    return super.scan(tree, null);
  }

  @Override
  public Void visitSwitchExpression(SwitchExpressionTree tree, Void unused) {
    return isFlat(tree.getCases())
        ? countOnce(tree.getExpression(), tree.getCases())
        : super.visitSwitchExpression(tree, null);
  }

  @Override
  public Void visitSwitch(SwitchTree tree, Void unused) {
    return hasPattern(tree.getCases()) && isFlat(tree.getCases())
        ? countOnce(tree.getExpression(), tree.getCases())
        : super.visitSwitch(tree, null);
  }

  private Void countOnce(ExpressionTree selector, List<? extends CaseTree> cases) {
    long counted = cases.stream().filter(arm -> !isDefault(arm)).count();
    long guards = cases.stream().filter(arm -> arm.getGuard() != null).count();
    branches += (int) Math.min(counted, 1 + guards);
    scan(selector, null);
    for (CaseTree arm : cases) {
      scan(arm.getGuard(), null);
      scan(arm.getBody(), null);
    }
    return null;
  }

  private static boolean hasPattern(List<? extends CaseTree> cases) {
    return cases.stream()
        .flatMap(arm -> arm.getLabels().stream())
        .anyMatch(PatternCaseLabelTree.class::isInstance);
  }

  private static boolean isFlat(List<? extends CaseTree> cases) {
    return !cases.isEmpty()
        && cases.stream()
            .allMatch(
                arm ->
                    arm.getCaseKind() == CaseTree.CaseKind.RULE
                        && !(arm.getBody() instanceof BlockTree));
  }

  private static boolean isBranch(Tree tree) {
    return switch (tree.getKind()) {
      case IF,
          FOR_LOOP,
          ENHANCED_FOR_LOOP,
          WHILE_LOOP,
          DO_WHILE_LOOP,
          CATCH,
          CONDITIONAL_EXPRESSION,
          CONDITIONAL_AND,
          CONDITIONAL_OR ->
          true;
      case CASE -> !isDefault((CaseTree) tree);
      default -> false;
    };
  }

  private static boolean isDefault(CaseTree tree) {
    return tree.getLabels().stream().anyMatch(DefaultCaseLabelTree.class::isInstance);
  }
}
