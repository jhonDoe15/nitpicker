package nitpicker.structure.measure;

import com.sun.source.tree.Tree;

public record Measure(int statements, int ownNesting, int maxNesting, int branches) {
  public static final Measure NOTHING = new Measure(0, 0, 0, 0);

  public static Measure ofBlock(Tree body) {
    return measure(body, 0);
  }

  public static Measure ofExpression(Tree body) {
    return measure(body, 1);
  }

  public Measure judgedInItsMethod() {
    return ownNesting > ListCallbacks.NESTING_LIMIT
        ? this
        : new Measure(statements, ownNesting, ownNesting, branches);
  }

  private static Measure measure(Tree body, int counted) {
    StatementCounter statements = new StatementCounter(counted);
    statements.scan(body, 0);
    BranchCounter branches = new BranchCounter();
    branches.scan(body, null);
    return new Measure(
        statements.statements(),
        statements.ownNesting(),
        statements.maxNesting(),
        branches.branches());
  }
}
