package nitpicker.structure.measure;

import com.sun.source.tree.BlockTree;
import com.sun.source.tree.CatchTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.ForLoopTree;
import com.sun.source.tree.IfTree;
import com.sun.source.tree.LambdaExpressionTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.StatementTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.TryTree;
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
    scan(branch.getCondition(), depth);
    scan(branch.getThenStatement(), depth);
    while (branch.getElseStatement() instanceof IfTree chained) {
      statements += 1;
      branch = chained;
      scan(branch.getCondition(), depth);
      scan(branch.getThenStatement(), depth);
    }
    return scan(branch.getElseStatement(), depth);
  }

  @Override
  public Void visitForLoop(ForLoopTree tree, Integer depth) {
    scan(tree.getCondition(), depth);
    return scan(tree.getStatement(), depth);
  }

  @Override
  public Void visitCatch(CatchTree tree, Integer depth) {
    return scan(tree.getBlock(), depth);
  }

  @Override
  public Void visitTry(TryTree tree, Integer depth) {
    scan(tree.getBlock(), depth);
    scan(tree.getCatches(), depth);
    return scan(tree.getFinallyBlock(), depth);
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
