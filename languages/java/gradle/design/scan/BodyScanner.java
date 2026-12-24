package nitpicker.designfacts.scan;

import com.sun.source.tree.BinaryTree;
import com.sun.source.tree.BlockTree;
import com.sun.source.tree.CaseTree;
import com.sun.source.tree.ConditionalExpressionTree;
import com.sun.source.tree.ExpressionTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.IfTree;
import com.sun.source.tree.MemberReferenceTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.NewClassTree;
import com.sun.source.tree.ReturnTree;
import com.sun.source.tree.SwitchExpressionTree;
import com.sun.source.tree.SwitchTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.TryTree;
import com.sun.source.tree.VariableTree;
import com.sun.source.util.TreePath;
import java.util.ArrayDeque;
import java.util.Collections;
import java.util.Comparator;
import java.util.Deque;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.designfacts.model.FieldInfo;
import nitpicker.designfacts.model.MethodInfo;
import nitpicker.designfacts.model.Ty;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.resolve.Arity;
import nitpicker.designfacts.resolve.Calls;
import nitpicker.designfacts.scope.Branches;
import nitpicker.designfacts.scope.Local;
import nitpicker.designfacts.scope.Statements;
import nitpicker.designfacts.syntax.Names;
import nitpicker.designfacts.syntax.Nullable;

public final class BodyScanner extends ScopeScanner {
  private final Body body;
  private final MethodTree method;
  private final BlockTree block;
  private final Decisions decisions;
  private final Arity arity;
  private final Set<Tree> chainTails = Collections.newSetFromMap(new IdentityHashMap<>());
  private final Set<Tree> consumed = Collections.newSetFromMap(new IdentityHashMap<>());
  private final Deque<Integer> finallyDepths = new ArrayDeque<>();
  private final Branches branches;
  private final Statements statements = new Statements();

  public BodyScanner(Usage usage, MethodTree method, BlockTree block) {
    super(usage, block);
    this.body = usage.body;
    this.method = method;
    this.block = block;
    this.decisions = new Decisions(typer, ctx);
    this.arity = new Arity(typer, ctx);
    this.branches = new Branches(block);
  }

  public void run() {
    TreePath path = new TreePath(ctx.unit.tree);
    Deque<TypeInfo> owners = new ArrayDeque<>();
    for (TypeInfo type = ctx.owner; type != null; type = type.outer) {
      owners.push(type);
    }
    for (TypeInfo type : owners) {
      path = new TreePath(path, type.tree);
    }
    scan(new TreePath(new TreePath(path, method), block), null);
    body.calls.sort(Comparator.comparingLong(fact -> fact.call.position()));
  }

  @Override
  public Void visitBlock(BlockTree tree, Void unused) {
    statements.enter(tree, tree.getStatements());
    return super.visitBlock(tree, null);
  }

  @Override
  public Void visitCase(CaseTree tree, Void unused) {
    statements.enter(tree, tree.getStatements());
    return super.visitCase(tree, null);
  }

  @Override
  public Void visitVariable(VariableTree tree, Void unused) {
    Tree initializer = tree.getInitializer();
    scan(initializer, null);
    Tree type = tree.getType();
    String name = tree.getName().toString();
    Ty ty = Names.isInferred(type) ? typer.typeOf(initializer, ctx) : typer.tyOf(type, ctx);
    ctx.declare(name, ty);
    mutations.declared(name, initializer);
    return null;
  }

  @Override
  public Void visitIf(IfTree tree, Void unused) {
    if (!chainTails.contains(tree)) {
      body.decisions.addAll(decisions.chain(tree, chainTails, consumed));
    }
    conditioned(tree.getCondition());
    scan(tree.getThenStatement(), null);
    scan(tree.getElseStatement(), null);
    return null;
  }

  @Override
  public Void visitSwitch(SwitchTree tree, Void unused) {
    return selection(tree, tree.getExpression(), tree.getCases());
  }

  @Override
  public Void visitSwitchExpression(SwitchExpressionTree tree, Void unused) {
    return selection(tree, tree.getExpression(), tree.getCases());
  }

  private Void selection(Tree tree, ExpressionTree selector, List<? extends CaseTree> cases) {
    Map<String, Object> decision = decisions.selection(selector, cases, ctx.unit.line(tree));
    if (decision != null) {
      body.decisions.add(decision);
    }
    conditioned(selector);
    ctx.push();
    scan(cases, null);
    ctx.pop();
    return null;
  }

  @Override
  public Void visitBinary(BinaryTree tree, Void unused) {
    boolean disjunction = tree.getKind() == Tree.Kind.CONDITIONAL_OR;
    boolean logical = disjunction || tree.getKind() == Tree.Kind.CONDITIONAL_AND;
    if (disjunction && !consumed.contains(tree)) {
      Map<String, Object> decision = decisions.disjunction(tree, consumed);
      if (decision != null) {
        body.decisions.add(decision);
      }
    }
    if (!logical) {
      return super.visitBinary(tree, null);
    }
    ctx.nesting.enterCondition();
    super.visitBinary(tree, null);
    ctx.nesting.leaveCondition();
    return null;
  }

  @Override
  public Void visitTry(TryTree tree, Void unused) {
    ctx.push();
    for (Tree resource : tree.getResources()) {
      scan(resource, null);
      closing(resource, tree.getBlock());
    }
    scan(tree.getBlock(), null);
    ctx.pop();
    scan(tree.getCatches(), null);
    if (tree.getFinallyBlock() != null) {
      finallyDepths.push(ctx.nesting.closures());
      scan(tree.getFinallyBlock(), null);
      finallyDepths.pop();
    }
    return null;
  }

  private void closing(Tree resource, Tree block) {
    Local local =
        resource instanceof VariableTree variable
            ? ctx.lookup(variable.getName().toString())
            : null;
    Ty ty = local != null ? local.ty() : typer.typeOf(resource, ctx);
    String key = local != null ? local.key : typer.keyOf(resource, ctx);
    MethodInfo close =
        ty.type() == null ? null : typer.lookup.method(ty.type(), "close", 0).method();
    if (close != null) {
      int line = ctx.unit.line(resource);
      Body.Call call = new Body.Call(close, line, key, true, ctx.unit.end(block), branch());
      body.calls.add(new Body.CallFact(call, null));
    }
  }

  private List<String> branch() {
    return branches.of(getCurrentPath());
  }

  @Override
  public Void visitReturn(ReturnTree tree, Void unused) {
    super.visitReturn(tree, null);
    boolean open = ctx.nesting.closures() == 0 && body.returnsField() == null;
    if (open && tree.getExpression() != null) {
      body.returns(returned(tree.getExpression()));
    }
    return null;
  }

  private @Nullable String returned(Tree expression) {
    Tree e = Names.unwrap(expression);
    if (e instanceof ConditionalExpressionTree conditional) {
      String found = returned(conditional.getTrueExpression());
      return found != null ? found : returned(conditional.getFalseExpression());
    }
    FieldInfo field = typer.fieldRef(e, ctx);
    if (field == null || field.owner != ctx.owner || field.isStatic) {
      return null;
    }
    return e instanceof IdentifierTree || e instanceof MemberSelectTree ? field.name : null;
  }

  @Override
  public Void visitMethodInvocation(MethodInvocationTree tree, Void unused) {
    boolean ownCall = ctx.insideClass() && Calls.onSelf(tree);
    Calls.Resolved resolved = ownCall ? Calls.Resolved.NONE : typer.calls.resolve(tree, ctx);
    if (resolved.target() != null) {
      record(tree, callTo(resolved.target(), resolved.receiver(), ctx.unit.callStart(tree)));
    }
    mutations.invoked(tree);
    return super.visitMethodInvocation(tree, null);
  }

  @Override
  public Void visitNewClass(NewClassTree tree, Void unused) {
    Calls.Resolved resolved = typer.calls.resolve(tree, ctx);
    if (resolved.target() != null) {
      record(tree, callTo(resolved.target(), resolved.receiver(), ctx.unit.start(tree)));
    }
    return super.visitNewClass(tree, null);
  }

  private Body.Call callTo(MethodInfo target, @Nullable String receiver, long position) {
    Integer finallyDepth = finallyDepths.peek();
    boolean cleanup = finallyDepth != null && finallyDepth == ctx.nesting.closures();
    int line = ctx.unit.lineAt(position);
    return new Body.Call(target, line, receiver, cleanup, position, branch());
  }

  private void record(Tree tree, Body.Call call) {
    Body.CallFact fact = new Body.CallFact(call, statements.placeOf(tree));
    mutations.register(tree, fact);
    body.calls.add(fact);
  }

  @Override
  public Void visitMemberReference(MemberReferenceTree tree, Void unused) {
    MethodInfo target = typer.references.resolve(tree, ctx, arity.of(getCurrentPath()));
    if (target != null) {
      body.references.add(target);
    }
    return super.visitMemberReference(tree, null);
  }

  @Override
  public Void visitIdentifier(IdentifierTree tree, Void unused) {
    usage.identifier(tree, getCurrentPath());
    body.references.addAll(typer.references.table(typer.fieldRef(tree, ctx)));
    return null;
  }

  @Override
  public Void visitMemberSelect(MemberSelectTree tree, Void unused) {
    usage.member(tree, getCurrentPath());
    body.references.addAll(typer.references.table(typer.fieldRef(tree, ctx)));
    return super.visitMemberSelect(tree, null);
  }
}
