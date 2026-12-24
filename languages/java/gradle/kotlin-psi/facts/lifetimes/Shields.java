package nitpicker.kotlinpsi.facts.lifetimes;

import java.util.Set;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtReturnExpression;

public final class Shields {
  static final String WITH_CONTEXT = "withContext";
  private static final Set<String> SWITCH = Set.of(WITH_CONTEXT);

  private final Set<String> names;

  public Shields(KtFile file) {
    this.names = Trees.withAliases(file, Set.of("NonCancellable"));
  }

  public boolean coversBody(KtNamedFunction function) {
    return KtPsiUtil.deparenthesize(valueOf(function.getBodyExpression()))
            instanceof KtCallExpression call
        && Invocations.calls(call, SWITCH)
        && isShield(call);
  }

  boolean isShield(KtCallExpression call) {
    return !Invocations.lambdasOf(call).isEmpty()
        && call.getValueArguments().stream()
            .map(argument -> argument.getArgumentExpression())
            .anyMatch(
                value -> !(value instanceof KtLambdaExpression) && Trees.mentions(value, names));
  }

  boolean surrounds(PsiElement element) {
    PsiElement parent = element.getParent();
    while (!Trees.isBoundary(parent)) {
      if (parent instanceof KtLambdaExpression lambda && isShieldBlock(lambda)) {
        return true;
      }
      parent = parent.getParent();
    }
    return false;
  }

  private boolean isShieldBlock(KtLambdaExpression lambda) {
    KtCallExpression host = Invocations.around(lambda);
    return host != null && isShield(host);
  }

  private static @Nullable KtExpression valueOf(@Nullable KtExpression body) {
    KtExpression only = Trees.soleStatement(body);
    return only instanceof KtReturnExpression end ? end.getReturnedExpression() : only;
  }
}
