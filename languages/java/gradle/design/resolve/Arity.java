package nitpicker.designfacts.resolve;

import com.sun.source.tree.AssignmentTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.ExpressionTree;
import com.sun.source.tree.LambdaExpressionTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.NewClassTree;
import com.sun.source.tree.ParenthesizedTree;
import com.sun.source.tree.ReturnTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.TypeCastTree;
import com.sun.source.tree.VariableTree;
import com.sun.source.util.TreePath;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import nitpicker.designfacts.model.MethodInfo;
import nitpicker.designfacts.model.Ty;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.scope.Ctx;

public final class Arity {
  public static final int UNKNOWN = -1;

  private static final Map<String, Integer> LIBRARY = new HashMap<>();

  static {
    register(0, "Runnable Callable Supplier BooleanSupplier IntSupplier LongSupplier");
    register(0, "DoubleSupplier");
    register(1, "Consumer Function Predicate UnaryOperator IntFunction IntPredicate");
    register(1, "IntConsumer IntUnaryOperator LongFunction LongPredicate LongConsumer");
    register(1, "LongUnaryOperator DoubleFunction DoublePredicate DoubleConsumer");
    register(1, "DoubleUnaryOperator ToIntFunction ToLongFunction ToDoubleFunction");
    register(1, "IntToLongFunction IntToDoubleFunction LongToIntFunction LongToDoubleFunction");
    register(1, "DoubleToIntFunction DoubleToLongFunction");
    register(2, "BiConsumer BiFunction BiPredicate BinaryOperator Comparator IntBinaryOperator");
    register(2, "LongBinaryOperator DoubleBinaryOperator ToIntBiFunction ToLongBiFunction");
    register(2, "ToDoubleBiFunction ObjIntConsumer ObjLongConsumer ObjDoubleConsumer");
  }

  private static void register(int arity, String names) {
    for (String name : names.split(" ", -1)) {
      LIBRARY.put(name, arity);
    }
  }

  private final Typer typer;
  private final Ctx ctx;

  public Arity(Typer typer, Ctx ctx) {
    this.typer = typer;
    this.ctx = ctx;
  }

  public int of(TreePath path) {
    TreePath at = path;
    while (at.getParentPath().getLeaf() instanceof ParenthesizedTree) {
      at = at.getParentPath();
    }
    Tree leaf = at.getLeaf();
    TreePath parentPath = at.getParentPath();
    return switch (parentPath.getLeaf()) {
      case VariableTree variable -> ofTy(typer.tyOf(variable.getType(), ctx));
      case TypeCastTree cast -> ofTy(typer.tyOf(cast.getType(), ctx));
      case AssignmentTree assignment -> ofTy(typer.typeOf(assignment.getVariable(), ctx));
      case ReturnTree returned -> returned(parentPath);
      default -> argument(parentPath.getLeaf(), leaf);
    };
  }

  private int returned(TreePath path) {
    TreePath current = path;
    while (!(current.getLeaf() instanceof LambdaExpressionTree
        || current.getLeaf() instanceof MethodTree
        || current.getLeaf() instanceof ClassTree)) {
      current = current.getParentPath();
    }
    MethodInfo own = Objects.requireNonNull(ctx.method);
    return current.getLeaf() == own.tree ? ofTy(typer.tyOf(own.returnType, ctx)) : UNKNOWN;
  }

  private int argument(Tree call, Tree leaf) {
    List<? extends ExpressionTree> arguments =
        switch (call) {
          case MethodInvocationTree invocation -> invocation.getArguments();
          case NewClassTree creation -> creation.getArguments();
          default -> List.of();
        };
    int index = arguments.indexOf(leaf);
    MethodInfo target = index < 0 ? null : typer.calls.resolve(call, ctx).target();
    if (target == null || index >= target.params.size() || target.params.get(index).varargs()) {
      return UNKNOWN;
    }
    Tree type = target.params.get(index).type();
    return ofTy(typer.tyOf(type, Ctx.forSignature(target)));
  }

  private int ofTy(Ty ty) {
    if (ty.type() == null) {
      return ty.text() == null ? UNKNOWN : LIBRARY.getOrDefault(ty.raw(), UNKNOWN);
    }
    TypeInfo type = ty.type();
    if (!type.isInterface() || typer.lookup.incomplete(type)) {
      return UNKNOWN;
    }
    Map<String, MethodInfo> abstracts = new LinkedHashMap<>();
    for (TypeInfo member : typer.lookup.chain(type)) {
      addAbstracts(member, abstracts);
    }
    return abstracts.size() == 1 ? abstracts.values().iterator().next().params.size() : UNKNOWN;
  }

  private static void addAbstracts(TypeInfo member, Map<String, MethodInfo> abstracts) {
    for (MethodInfo method : member.methods) {
      if (method.tree != null && !method.isStatic() && method.body() == null) {
        abstracts.putIfAbsent(method.name + "(" + Lookup.signature(method), method);
      }
    }
  }
}
