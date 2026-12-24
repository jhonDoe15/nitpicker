package nitpicker.kotlinpsi.catches;

import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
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
      String call = calleeOf(lambda);
      return call != null && BUILDERS.contains(call);
    }
    return up instanceof KtFunction function && function.hasModifier(KtTokens.SUSPEND_KEYWORD);
  }

  private static boolean runsWithCaller(PsiElement element) {
    if (element instanceof KtLambdaExpression lambda) {
      String call = calleeOf(lambda);
      return call != null && INLINE.contains(call);
    }
    return element instanceof KtFunctionLiteral
        || !(element instanceof KtFunction
            || element instanceof KtPropertyAccessor
            || element instanceof KtClassOrObject
            || element instanceof KtFile);
  }

  private static @Nullable String calleeOf(KtLambdaExpression lambda) {
    return Shapes.calledName(Shapes.callTaking(lambda.getParent()));
  }
}
