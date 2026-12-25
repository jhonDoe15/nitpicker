package nitpicker.structure.measure;

import com.sun.source.tree.ExpressionTree;
import com.sun.source.tree.LambdaExpressionTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.ParenthesizedTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.TypeCastTree;
import java.util.List;
import java.util.Optional;
import java.util.Set;

public final class ListCallbacks {
  public static final int NESTING_LIMIT = 2;

  private static final Set<String> LIST_CALLS =
      Set.of(
          "forEach",
          "forEachOrdered",
          "map",
          "mapToInt",
          "mapToLong",
          "mapToDouble",
          "mapToObj",
          "flatMap",
          "filter",
          "peek",
          "anyMatch",
          "allMatch",
          "noneMatch",
          "removeIf",
          "replaceAll",
          "ifPresent",
          "ifPresentOrElse");

  private ListCallbacks() {}

  public static List<LambdaExpressionTree> of(MethodInvocationTree call) {
    if (call.getMethodSelect() instanceof MemberSelectTree select
        && LIST_CALLS.contains(select.getIdentifier().toString())) {
      return call.getArguments().stream()
          .map(ListCallbacks::lambdaOf)
          .flatMap(Optional::stream)
          .toList();
    }
    return List.of();
  }

  private static Optional<LambdaExpressionTree> lambdaOf(ExpressionTree expression) {
    Tree value = expression;
    while (value instanceof ParenthesizedTree || value instanceof TypeCastTree) {
      value =
          value instanceof TypeCastTree cast
              ? cast.getExpression()
              : ((ParenthesizedTree) value).getExpression();
    }
    return value instanceof LambdaExpressionTree lambda ? Optional.of(lambda) : Optional.empty();
  }
}
