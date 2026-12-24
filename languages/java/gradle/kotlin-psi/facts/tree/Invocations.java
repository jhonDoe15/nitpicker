package nitpicker.kotlinpsi.facts.tree;

import static nitpicker.kotlinpsi.syntax.Psi.isNamed;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;
import org.jetbrains.kotlin.psi.KtValueArgumentList;
import org.jetbrains.kotlin.psi.ValueArgument;
import org.jetbrains.kotlin.psi.psiUtil.KtPsiUtilKt;

public final class Invocations {
  private Invocations() {}

  public static @Nullable String calleeName(KtCallExpression call) {
    return nameOf(call.getCalleeExpression());
  }

  public static boolean calls(KtCallExpression call, Set<String> names) {
    return isNamed(call.getCalleeExpression(), names);
  }

  public static PsiElement withReceiver(KtCallExpression call) {
    KtQualifiedExpression qualified = KtPsiUtilKt.getQualifiedExpressionForSelector(call);
    return qualified == null ? call : qualified;
  }

  public static @Nullable KtCallExpression around(KtExpression argument) {
    PsiElement holder = Trees.outermost(argument).getParent();
    if (!(holder instanceof KtValueArgument)) {
      return null;
    }
    PsiElement owner = PsiTreeUtil.skipParentsOfType(holder, KtValueArgumentList.class);
    return owner instanceof KtCallExpression call ? call : null;
  }

  public static List<KtLambdaExpression> lambdasOf(KtCallExpression call) {
    List<KtLambdaExpression> lambdas = new ArrayList<>();
    for (ValueArgument argument : call.getValueArguments()) {
      if (valueOf(argument) instanceof KtLambdaExpression lambda) {
        lambdas.add(lambda);
      }
    }
    return lambdas;
  }

  public static KtExpression valueOf(ValueArgument argument) {
    return KtPsiUtil.deparenthesize(argument.getArgumentExpression());
  }
}
