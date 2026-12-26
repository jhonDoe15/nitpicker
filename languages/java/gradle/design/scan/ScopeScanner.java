package nitpicker.designfacts.scan;

import com.sun.source.tree.AssignmentTree;
import com.sun.source.tree.BindingPatternTree;
import com.sun.source.tree.BlockTree;
import com.sun.source.tree.CatchTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.CompoundAssignmentTree;
import com.sun.source.tree.ConditionalExpressionTree;
import com.sun.source.tree.DoWhileLoopTree;
import com.sun.source.tree.EnhancedForLoopTree;
import com.sun.source.tree.ForLoopTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.LambdaExpressionTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.UnaryTree;
import com.sun.source.tree.VariableTree;
import com.sun.source.tree.WhileLoopTree;
import com.sun.source.util.TreePathScanner;
import com.sun.source.util.TreeScanner;
import java.util.HashSet;
import java.util.Set;
import nitpicker.designfacts.model.Ty;
import nitpicker.designfacts.resolve.Typer;
import nitpicker.designfacts.scope.Ctx;
import nitpicker.designfacts.syntax.Nullable;

abstract class ScopeScanner extends TreePathScanner<Void, Void> {
  protected final Typer typer;
  protected final Ctx ctx;
  protected final Usage usage;
  protected final Mutations mutations;

  ScopeScanner(Usage usage, Tree block) {
    this.usage = usage;
    this.typer = usage.typer;
    this.ctx = usage.ctx;
    this.mutations = new Mutations(typer, ctx, block);
  }

  protected final void conditioned(@Nullable Tree condition) {
    if (condition != null) {
      ctx.nesting.enterCondition();
      scan(condition, null);
      ctx.nesting.leaveCondition();
    }
  }

  @Override
  public Void visitBlock(BlockTree tree, Void unused) {
    ctx.push();
    super.visitBlock(tree, null);
    ctx.pop();
    return null;
  }

  @Override
  public Void visitClass(ClassTree tree, Void unused) {
    usage.captured(capturedNames(tree));
    ctx.enterClass();
    ctx.nesting.enterClosure();
    ctx.push();
    scan(tree.getMembers(), null);
    ctx.pop();
    ctx.nesting.leaveClosure();
    ctx.leaveClass();
    return null;
  }

  private static Set<String> capturedNames(ClassTree tree) {
    Set<String> names = new HashSet<>();
    new TreeScanner<Void, Void>() {
      @Override
      public Void visitIdentifier(IdentifierTree identifier, Void unused) {
        names.add(identifier.getName().toString());
        return null;
      }

      @Override
      public Void visitMemberSelect(MemberSelectTree select, Void unused) {
        names.add(select.getIdentifier().toString());
        return super.visitMemberSelect(select, null);
      }
    }.scan(tree, null);
    return names;
  }

  @Override
  public Void visitMethod(MethodTree tree, Void unused) {
    ctx.push();
    super.visitMethod(tree, null);
    ctx.pop();
    return null;
  }

  @Override
  public Void visitAssignment(AssignmentTree tree, Void unused) {
    mutations.assigned(tree.getVariable());
    return super.visitAssignment(tree, null);
  }

  @Override
  public Void visitCompoundAssignment(CompoundAssignmentTree tree, Void unused) {
    mutations.assigned(tree.getVariable());
    return super.visitCompoundAssignment(tree, null);
  }

  @Override
  public Void visitUnary(UnaryTree tree, Void unused) {
    if (Mutations.isStep(tree)) {
      mutations.assigned(tree.getExpression());
    }
    return super.visitUnary(tree, null);
  }

  @Override
  public Void visitBindingPattern(BindingPatternTree tree, Void unused) {
    VariableTree variable = tree.getVariable();
    ctx.declare(variable.getName().toString(), typer.tyOf(variable.getType(), ctx));
    return null;
  }

  @Override
  public Void visitForLoop(ForLoopTree tree, Void unused) {
    ctx.push();
    scan(tree.getInitializer(), null);
    conditioned(tree.getCondition());
    scan(tree.getUpdate(), null);
    scan(tree.getStatement(), null);
    ctx.pop();
    return null;
  }

  @Override
  public Void visitEnhancedForLoop(EnhancedForLoopTree tree, Void unused) {
    scan(tree.getExpression(), null);
    ctx.push();
    VariableTree variable = tree.getVariable();
    ctx.declare(variable.getName().toString(), typer.tyOf(variable.getType(), ctx));
    scan(tree.getStatement(), null);
    ctx.pop();
    return null;
  }

  @Override
  public Void visitCatch(CatchTree tree, Void unused) {
    ctx.push();
    ctx.declare(tree.getParameter().getName().toString(), Ty.UNKNOWN);
    scan(tree.getBlock(), null);
    ctx.pop();
    return null;
  }

  @Override
  public Void visitLambdaExpression(LambdaExpressionTree tree, Void unused) {
    ctx.nesting.enterClosure();
    ctx.push();
    for (VariableTree parameter : tree.getParameters()) {
      ctx.declare(parameter.getName().toString(), typer.tyOf(parameter.getType(), ctx));
    }
    scan(tree.getBody(), null);
    ctx.pop();
    ctx.nesting.leaveClosure();
    return null;
  }

  @Override
  public Void visitWhileLoop(WhileLoopTree tree, Void unused) {
    conditioned(tree.getCondition());
    scan(tree.getStatement(), null);
    return null;
  }

  @Override
  public Void visitDoWhileLoop(DoWhileLoopTree tree, Void unused) {
    scan(tree.getStatement(), null);
    conditioned(tree.getCondition());
    return null;
  }

  @Override
  public Void visitConditionalExpression(ConditionalExpressionTree tree, Void unused) {
    conditioned(tree.getCondition());
    scan(tree.getTrueExpression(), null);
    scan(tree.getFalseExpression(), null);
    return null;
  }
}
