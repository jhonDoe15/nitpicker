package nitpicker.kotlinpsi.catches;

import static nitpicker.kotlinpsi.syntax.Psi.isNamed;

import java.util.Set;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtFunction;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;

final class Coroutines {
  private static final Set<String> BUILDERS =
      Set.of(
          "launch",
          "async",
          "runBlocking",
          "withContext",
          "coroutineScope",
          "supervisorScope",
          "withTimeout",
          "withTimeoutOrNull",
          "runTest",
          "flow",
          "channelFlow",
          "callbackFlow",
          "produce",
          "actor",
          "future",
          "promise",
          "suspend");
  private static final Set<String> INLINE =
      Set.of(
          "let",
          "run",
          "also",
          "apply",
          "with",
          "use",
          "takeIf",
          "takeUnless",
          "repeat",
          "forEach",
          "forEachIndexed",
          "map",
          "mapNotNull",
          "mapIndexed",
          "flatMap",
          "filter",
          "filterNot",
          "fold",
          "any",
          "all",
          "none",
          "first",
          "firstOrNull",
          "sumOf",
          "associate",
          "associateBy",
          "associateWith",
          "groupBy",
          "onEach",
          "synchronized",
          "withLock",
          "getOrElse",
          "getOrPut",
          "ifEmpty",
          "buildList",
          "buildMap",
          "buildSet",
          "buildString",
          "measureTimeMillis",
          "measureTime",
          "runCatching",
          "collect",
          "collectLatest",
          "transform");

  private Coroutines() {}

  static boolean suspending(PsiElement start) {
    PsiElement up = start.getParent();
    while (runsWithCaller(up)) {
      up = up.getParent();
    }
    if (up instanceof KtLambdaExpression lambda) {
      return isTakenBy(BUILDERS, lambda);
    }
    return up instanceof KtFunction function && function.hasModifier(KtTokens.SUSPEND_KEYWORD);
  }

  private static boolean runsWithCaller(PsiElement element) {
    if (element instanceof KtLambdaExpression lambda) {
      return isTakenBy(INLINE, lambda);
    }
    return element instanceof KtFunctionLiteral
        || !(element instanceof KtFunction
            || element instanceof KtPropertyAccessor
            || element instanceof KtClassOrObject
            || element instanceof KtFile);
  }

  private static boolean isTakenBy(Set<String> names, KtLambdaExpression lambda) {
    KtCallExpression call = Shapes.callTaking(lambda.getParent());
    return call != null && isNamed(call.getCalleeExpression(), names);
  }
}
