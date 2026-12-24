package nitpicker.kotlinpsi.facts.launches;

import static nitpicker.kotlinpsi.syntax.Psi.withoutTypeArguments;

import java.util.Set;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtTypeReference;

final class ImplicitScope {
  static final Set<String> NESTED =
      Set.of(
          "coroutineScope",
          "supervisorScope",
          "runBlocking",
          "withContext",
          "withTimeout",
          "withTimeoutOrNull");
  static final Set<String> TRANSPARENT =
      Set.of(
          "let",
          "also",
          "forEach",
          "forEachIndexed",
          "repeat",
          "takeIf",
          "takeUnless",
          "use",
          "map",
          "mapNotNull",
          "filter");
  private static final Set<String> LAUNCHERS = Set.of("launch", "async", "produce");
  private static final String SCOPE = "CoroutineScope";

  private ImplicitScope() {}

  static @Nullable String around(KtCallExpression use) {
    PsiElement parent = use.getParent();
    while (!Trees.isBoundary(parent)) {
      if (parent instanceof KtLambdaExpression lambda && !isTransparent(lambda)) {
        return isBuilder(Invocations.around(lambda)) ? "builder" : null;
      }
      parent = parent.getParent();
    }
    return parent instanceof KtNamedFunction function ? of(function) : null;
  }

  private static boolean isTransparent(KtLambdaExpression lambda) {
    KtCallExpression host = Invocations.around(lambda);
    return host != null && Invocations.calls(host, TRANSPARENT);
  }

  private static boolean isBuilder(@Nullable KtCallExpression host) {
    return host != null && (Invocations.calls(host, NESTED) || Invocations.calls(host, LAUNCHERS));
  }

  private static @Nullable String of(KtNamedFunction function) {
    KtTypeReference receiver = function.getReceiverTypeReference();
    if (receiver != null) {
      return SCOPE.equals(receiver.getText().replace("?", "").trim()) ? "extension" : null;
    }
    KtClassOrObject owner = PsiTreeUtil.getParentOfType(function, KtClassOrObject.class);
    return owner != null && !function.isLocal() && isScope(owner) ? "class" : null;
  }

  private static boolean isScope(KtClassOrObject owner) {
    return owner.getSuperTypeListEntries().stream()
        .map(entry -> withoutTypeArguments(entry.getTypeReference().getText()).trim())
        .anyMatch(SCOPE::equals);
  }
}
