package nitpicker.designfacts.scan;

import com.sun.source.tree.AssignmentTree;
import com.sun.source.tree.BinaryTree;
import com.sun.source.tree.CompoundAssignmentTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.InstanceOfTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.NewClassTree;
import com.sun.source.tree.ParenthesizedTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.TryTree;
import com.sun.source.tree.UnaryTree;
import com.sun.source.util.TreePath;
import java.util.Objects;
import java.util.Set;
import nitpicker.designfacts.model.FieldInfo;
import nitpicker.designfacts.model.MethodInfo;
import nitpicker.designfacts.model.Ty;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.resolve.Typer;
import nitpicker.designfacts.scope.Ctx;
import nitpicker.designfacts.scope.Local;
import nitpicker.designfacts.syntax.Names;
import nitpicker.designfacts.syntax.Nullable;

public final class Usage {
  private record Value(String key, TypeInfo type, int param) {}

  private record Member(String name, boolean stored) {}

  final Body body;
  final Typer typer;
  final Ctx ctx;

  public Usage(Body body, Typer typer, Ctx ctx) {
    this.body = body;
    this.typer = typer;
    this.ctx = ctx;
  }

  public void identifier(IdentifierTree tree, TreePath path) {
    String name = tree.getName().toString();
    if (ctx.insideClass() || Positions.isSelf(name) || Positions.isCalled(tree, path)) {
      return;
    }
    Local local = ctx.lookup(name);
    if (local == null) {
      bareField(name);
    } else if (local.param >= 0) {
      parameter(local, path);
    }
  }

  private void bareField(String name) {
    FieldInfo field = typer.lookup.bareField(name, ctx.owner);
    if (field != null && field.owner == ctx.owner && !field.isStatic) {
      body.ownFields.add(name);
    }
  }

  private void parameter(Local local, TreePath path) {
    Body.Use use = body.uses.get(local.param);
    if (use == null) {
      return;
    }
    if (ctx.nesting.insideClosure()) {
      use.hide();
      return;
    }
    TreePath current = path;
    while (current.getParentPath().getLeaf() instanceof ParenthesizedTree) {
      current = current.getParentPath();
    }
    passed(use, current.getLeaf(), current.getParentPath().getLeaf());
  }

  private void passed(Body.Use use, Tree child, Tree parent) {
    switch (parent) {
      case MethodInvocationTree call -> forward(use, call, call.getArguments().indexOf(child));
      case NewClassTree creation -> forward(use, creation, creation.getArguments().indexOf(child));
      default -> {
        if (!Positions.isInspected(parent)) {
          use.hide();
        }
      }
    }
  }

  private void forward(Body.Use use, Tree call, int position) {
    MethodInfo target = typer.calls.resolve(call, ctx).target();
    if (target == null || position < 0 || position >= target.fixedCount()) {
      use.hide();
      return;
    }
    use.forwards.add(new Body.Forward(target, position));
  }

  public void member(MemberSelectTree select, TreePath path) {
    if (ctx.insideClass()) {
      return;
    }
    Tree base = Names.unparen(select.getExpression());
    if (Names.isThis(base)) {
      ownField(select.getIdentifier().toString());
    }
    Value value = valueOf(base);
    if (value != null) {
      read(value, select, path);
    }
  }

  private void read(Value value, MemberSelectTree select, TreePath path) {
    TypeInfo type = value.type();
    Member read = memberOf(type, select, path);
    if (value.param() >= 0 && type.isAsked()) {
      use(value.param(), read.name());
    }
    if (type.isShaped() && !isWrite(path.getParentPath().getLeaf(), select)) {
      int line = ctx.unit.line(select);
      record(body.reads.computeIfAbsent(value.key(), key -> new Body.Read(type, line)), read);
    }
  }

  private void ownField(String name) {
    FieldInfo field = ctx.owner.field(name);
    if (field != null && !field.isStatic) {
      body.ownFields.add(name);
    }
  }

  private Member memberOf(TypeInfo type, MemberSelectTree select, TreePath path) {
    String member = select.getIdentifier().toString();
    Tree parent = path.getParentPath().getLeaf();
    if (!Positions.isCalled(select, path)) {
      return new Member(member, holdsState(type, member, path));
    }
    MethodInfo target = typer.calls.resolve(parent, ctx).target();
    if (target == null) {
      return new Member(member, false);
    }
    String stored = returnedField(target);
    return stored == null
        ? new Member(member, false)
        : new Member(stored, holdsState(target.owner, stored, path.getParentPath()));
  }

  private boolean holdsState(TypeInfo type, String name, TreePath read) {
    FieldInfo field = typer.lookup.field(type, name);
    if (field == null || field.isStatic) {
      return false;
    }
    return !(Positions.asksObject(read) && typer.isCollaborator(field));
  }

  private @Nullable String returnedField(MethodInfo method) {
    if (method.accessorField() != null) {
      return method.accessorField();
    }
    if (method.isStatic() || !method.params.isEmpty()) {
      return null;
    }
    String returned = Names.returnedName(method.body());
    return returned != null && isStored(method.owner, returned) ? returned : null;
  }

  private boolean isStored(TypeInfo type, String name) {
    FieldInfo field = typer.lookup.field(type, name);
    return field != null && !field.isStatic;
  }

  private static boolean isWrite(Tree parent, Tree select) {
    return switch (parent) {
      case AssignmentTree assignment -> assignment.getVariable() == select;
      case CompoundAssignmentTree compound -> compound.getVariable() == select;
      case UnaryTree unary -> Mutations.isStep(unary);
      default -> false;
    };
  }

  private @Nullable Value valueOf(Tree base) {
    if (base instanceof IdentifierTree identifier) {
      return identifierValue(identifier.getName().toString());
    }
    boolean ownField =
        base instanceof MemberSelectTree select
            && Names.isThis(Names.unparen(select.getExpression()));
    String name = ownField ? ((MemberSelectTree) base).getIdentifier().toString() : null;
    FieldInfo field = name == null ? null : typer.lookup.field(ctx.owner, name);
    return field == null ? null : fieldValue(field);
  }

  private @Nullable Value identifierValue(String name) {
    if (Positions.isSelf(name)) {
      return null;
    }
    Local local = ctx.lookup(name);
    if (local != null) {
      return valued(local.key, local.ty(), local.param);
    }
    FieldInfo field = typer.lookup.bareField(name, ctx.owner);
    return field == null ? null : fieldValue(field);
  }

  private @Nullable Value fieldValue(FieldInfo field) {
    return valued("this." + field.name, typer.fieldType(field), -1);
  }

  private static @Nullable Value valued(String key, Ty ty, int param) {
    TypeInfo type = ty.type();
    return type == null ? null : new Value(key, type, param);
  }

  private void record(Body.Read read, Member member) {
    read.fields.add(member.name());
    if (ctx.nesting.insideCondition() && member.stored()) {
      read.decided.add(member.name());
    }
  }

  private void use(int param, String field) {
    Body.Use use = Objects.requireNonNull(body.uses.get(param));
    use.fields.add(field);
    if (ctx.nesting.insideClosure()) {
      use.hide();
    }
  }

  public void captured(Set<String> names) {
    for (String name : names) {
      Local local = ctx.lookup(name);
      Body.Use use = local == null ? null : body.uses.get(local.param);
      if (use != null) {
        use.hide();
      }
      if (local == null) {
        ownField(name);
      }
    }
  }

  private static final class Positions {
    private Positions() {}

    private static boolean isSelf(String name) {
      return "this".equals(name) || "super".equals(name);
    }

    private static boolean isCalled(Tree tree, TreePath path) {
      return path.getParentPath().getLeaf() instanceof MethodInvocationTree call
          && call.getMethodSelect() == tree;
    }

    private static boolean isInspected(Tree parent) {
      return switch (parent) {
        case MemberSelectTree select -> true;
        case BinaryTree binary ->
            binary.getKind() == Tree.Kind.EQUAL_TO || binary.getKind() == Tree.Kind.NOT_EQUAL_TO;
        case InstanceOfTree check -> true;
        case TryTree resource -> true;
        default -> false;
      };
    }

    private static boolean asksObject(TreePath read) {
      TreePath value = read;
      while (value.getParentPath().getLeaf() instanceof ParenthesizedTree) {
        value = value.getParentPath();
      }
      TreePath parent = value.getParentPath();
      return parent.getLeaf() instanceof MemberSelectTree select
          && parent.getParentPath().getLeaf() instanceof MethodInvocationTree call
          && call.getMethodSelect() == select
          && !select.getIdentifier().contentEquals("equals");
    }
  }
}
