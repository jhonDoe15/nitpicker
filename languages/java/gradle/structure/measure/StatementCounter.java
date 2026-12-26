package nitpicker.structure.measure;

import com.sun.source.tree.BlockTree;
import com.sun.source.tree.CatchTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.DoWhileLoopTree;
import com.sun.source.tree.EnhancedForLoopTree;
import com.sun.source.tree.ForLoopTree;
import com.sun.source.tree.IfTree;
import com.sun.source.tree.LambdaExpressionTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.StatementTree;
import com.sun.source.tree.SwitchExpressionTree;
import com.sun.source.tree.SwitchTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.TryTree;
import com.sun.source.tree.WhileLoopTree;
import com.sun.source.util.TreeScanner;

final class StatementCounter extends TreeScanner<Void, Integer> {
  private int statements;
  private int ownNesting;
  private int maxNesting;

  StatementCounter(int counted) {
    statements = counted;
  }

  int statements() {
    return statements;
  }

  int ownNesting() {
    return ownNesting;
  }

  int maxNesting() {
    return maxNesting;
  }

  @Override
  public Void scan(Tree tree, Integer depth) {
    if (tree == null || tree instanceof ClassTree || tree instanceof LambdaExpressionTree) {
      return null;
    }
    if (tree instanceof StatementTree && !(tree instanceof BlockTree)) {
      statements += 1;
    }
    int next = isControl(tree) ? depth + 1 : depth;
    ownNesting = Math.max(ownNesting, next);
    maxNesting = Math.max(maxNesting, next);
    return super.scan(tree, next);
  }

  @Override
  public Void visitMethodInvocation(MethodInvocationTree tree, Integer depth) {
    for (LambdaExpressionTree lambda : ListCallbacks.of(tree)) {
      int joined = joinedNesting(lambda);
      if (joined > 0) {
        maxNesting = Math.max(maxNesting, depth + 1 + joined);
      }
    }
    return super.visitMethodInvocation(tree, depth);
  }

  @Override
  public Void visitIf(IfTree tree, Integer depth) {
    IfTree branch = tree;
    scan(branch.getCondition(), depth - 1);
    scan(branch.getThenStatement(), depth);
    while (branch.getElseStatement() instanceof IfTree chained) {
      statements += 1;
      branch = chained;
      scan(branch.getCondition(), depth - 1);
      scan(branch.getThenStatement(), depth);
    }
    return scan(branch.getElseStatement(), depth);
  }

  @Override
  public Void visitForLoop(ForLoopTree tree, Integer depth) {
    readAside(tree.getInitializer(), depth - 1);
    readAside(tree.getUpdate(), depth - 1);
    scan(tree.getCondition(), depth - 1);
    return scan(tree.getStatement(), depth);
  }

  @Override
  public Void visitEnhancedForLoop(EnhancedForLoopTree tree, Integer depth) {
    scan(tree.getVariable(), depth);
    scan(tree.getExpression(), depth - 1);
    return scan(tree.getStatement(), depth);
  }

  @Override
  public Void visitWhileLoop(WhileLoopTree tree, Integer depth) {
    scan(tree.getCondition(), depth - 1);
    return scan(tree.getStatement(), depth);
  }

  @Override
  public Void visitDoWhileLoop(DoWhileLoopTree tree, Integer depth) {
    scan(tree.getStatement(), depth);
    return scan(tree.getCondition(), depth - 1);
  }

  @Override
  public Void visitSwitch(SwitchTree tree, Integer depth) {
    scan(tree.getExpression(), depth - 1);
    return scan(tree.getCases(), depth);
  }

  @Override
  public Void visitSwitchExpression(SwitchExpressionTree tree, Integer depth) {
    scan(tree.getExpression(), depth - 1);
    return scan(tree.getCases(), depth);
  }

  @Override
  public Void visitCatch(CatchTree tree, Integer depth) {
    return scan(tree.getBlock(), depth);
  }

  @Override
  public Void visitTry(TryTree tree, Integer depth) {
    readAside(tree.getResources(), depth);
    scan(tree.getBlock(), depth);
    scan(tree.getCatches(), depth);
    return scan(tree.getFinallyBlock(), depth);
  }

  private void readAside(Iterable<? extends Tree> trees, int depth) {
    int counted = statements;
    scan(trees, depth);
    statements = counted;
  }

  private static int joinedNesting(LambdaExpressionTree lambda) {
    StatementCounter counter = new StatementCounter(0);
    counter.scan(lambda.getBody(), 0);
    return counter.ownNesting() > ListCallbacks.NESTING_LIMIT ? 0 : counter.maxNesting();
  }

  private static boolean isControl(Tree tree) {
    return switch (tree.getKind()) {
      case IF,
          FOR_LOOP,
          ENHANCED_FOR_LOOP,
          WHILE_LOOP,
          DO_WHILE_LOOP,
          SWITCH,
          SWITCH_EXPRESSION,
          CATCH ->
          true;
      default -> false;
    };
  }
}
