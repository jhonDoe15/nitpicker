package nitpicker.kotlinpsi.design.value;

import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpressionWithTypeRHS;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtPostfixExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;

final class ScopeCalls {
  private static final Set<String> MUTATORS =
      Set.of(
          "add",
          "addAll",
          "addFirst",
          "addLast",
          "remove",
          "removeAll",
          "removeAt",
          "removeFirst",
          "removeLast",
          "removeIf",
          "retainAll",
          "clear",
          "put",
          "putAll",
          "putIfAbsent",
          "set",
          "sort",
          "sortBy",
          "sortByDescending",
          "sortWith",
          "sortDescending",
          "shuffle",
          "reverse",
          "fill",
          "replaceAll",
          "compute",
          "computeIfAbsent",
          "computeIfPresent",
          "merge",
          "push",
          "pop",
          "poll",
          "offer",
          "append",
          "insert",
          "getOrPut",
          "appendLine",
          "appendRange",
          "appendCodePoint",
          "insertRange",
          "delete",
          "deleteCharAt",
          "replace",
          "setLength",
          "setCharAt",
          "removeFirstOrNull",
          "removeLastOrNull");
  private static final Set<String> KEEPS_VALUE = Set.of("also", "apply");
  private static final Set<String> TAKES_VALUE = Set.of("also", "let");
  private static final Set<String> SCOPES = Set.of("also", "apply", "let", "run");
  private static final int HOPS = 8;

  private record Hop(KtCallExpression call, String name) {
    private boolean keepsValue() {
      return KEEPS_VALUE.contains(name);
    }

    private KtExpression result() {
      return wrapped(Ps.selectorCall(call));
    }

    private @Nullable Hop next() {
      return keepsValue() ? hop(result()) : null;
    }
  }

  private final Ctx ctx;

  ScopeCalls(Ctx ctx) {
    this.ctx = ctx;
  }

  @Nullable
  String mutator(KtCallExpression call) {
    String name = String.valueOf(Ps.name(call));
    return MUTATORS.contains(name) && ctx.calls.target(call) == null ? name : null;
  }

  static KtExpression climb(KtExpression value) {
    KtExpression current = wrapped(value);
    Hop hop = hop(current);
    for (int hops = 0; hops < HOPS && hop != null && hop.keepsValue(); hops++) {
      current = hop.result();
      hop = hop(current);
    }
    return current;
  }

  @Nullable
  String change(KtExpression value) {
    KtExpression current = wrapped(value);
    KtCallExpression with = withOn(current);
    if (with != null) {
      return changeIn(with, "with");
    }
    String change = null;
    Hop hop = hop(current);
    for (int hops = 0; hops < HOPS && hop != null && change == null; hops++) {
      change = changeIn(hop.call(), hop.name());
      hop = hop.next();
    }
    return change;
  }

  private static KtExpression wrapped(KtExpression value) {
    KtExpression current = value;
    while (wraps(current.getParent())) {
      current = (KtExpression) current.getParent();
    }
    return current;
  }

  private static boolean wraps(PsiElement parent) {
    if (parent instanceof KtPostfixExpression postfix) {
      return postfix.getOperationToken() == KtTokens.EXCLEXCL;
    }
    return parent instanceof KtParenthesizedExpression
        || parent instanceof KtBinaryExpressionWithTypeRHS;
  }

  private static @Nullable Hop hop(KtExpression value) {
    return value.getParent() instanceof KtQualifiedExpression qualified
            && qualified.getSelectorExpression() instanceof KtCallExpression call
            && SCOPES.contains(String.valueOf(Ps.name(call)))
        ? new Hop(call, String.valueOf(Ps.name(call)))
        : null;
  }

  private static @Nullable KtCallExpression withOn(KtExpression value) {
    KtCallExpression call = takingFirst(value);
    return call != null && "with".equals(Ps.name(call)) ? call : null;
  }

  static @Nullable KtCallExpression takingFirst(KtExpression value) {
    KtCallExpression call = Shapes.callTaking(value.getParent());
    return call != null && call.getValueArguments().get(0) == value.getParent() ? call : null;
  }

  private @Nullable String changeIn(KtCallExpression scope, String name) {
    List<KtLambdaArgument> lambdas = scope.getLambdaArguments();
    KtLambdaExpression lambda = lambdas.isEmpty() ? null : lambdas.get(0).getLambdaExpression();
    if (lambda == null) {
      return null;
    }
    String parameter = TAKES_VALUE.contains(name) ? parameterOf(lambda) : null;
    for (KtCallExpression call : PsiTreeUtil.findChildrenOfType(lambda, KtCallExpression.class)) {
      String change = onScoped(call, parameter) ? mutator(call) : null;
      if (change != null) {
        return change;
      }
    }
    return null;
  }

  private static @Nullable String parameterOf(KtLambdaExpression lambda) {
    List<KtParameter> parameters = lambda.getValueParameters();
    return parameters.isEmpty() ? "it" : parameters.get(0).getName();
  }

  private static boolean onScoped(KtCallExpression call, @Nullable String parameter) {
    KtExpression receiver = Ps.receiverOf(call);
    if (parameter == null) {
      return receiver == null || receiver instanceof KtThisExpression;
    }
    return receiver instanceof KtNameReferenceExpression name
        && parameter.equals(name.getReferencedName());
  }
}
