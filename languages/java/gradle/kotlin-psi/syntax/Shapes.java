package nitpicker.kotlinpsi.syntax;

import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.List;
import java.util.function.Function;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.tree.IElementType;
import org.jetbrains.kotlin.psi.KtAnnotatedExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtConstantExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLabeledExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;

public final class Shapes {
  private Shapes() {}

  public static @Nullable KtExpression selected(@Nullable KtExpression expression) {
    return expression instanceof KtQualifiedExpression qualified
        ? qualified.getSelectorExpression()
        : expression;
  }

  public static @Nullable String calledName(@Nullable PsiElement element) {
    return element instanceof KtCallExpression call ? nameOf(call.getCalleeExpression()) : null;
  }

  public static @Nullable String nameOrCallee(@Nullable PsiElement element) {
    return element instanceof KtCallExpression ? calledName(element) : nameOf(element);
  }

  public static @Nullable KtCallExpression callTaking(PsiElement argument) {
    if (!(argument instanceof KtValueArgument)) {
      return null;
    }
    PsiElement owner = argument.getParent();
    PsiElement call = argument instanceof KtLambdaArgument ? owner : owner.getParent();
    return call instanceof KtCallExpression taking ? taking : null;
  }

  public static @Nullable KtCallExpression hostOf(KtLambdaExpression lambda) {
    PsiElement parent = lambda.getParent();
    while (parent instanceof KtLabeledExpression
        || parent instanceof KtAnnotatedExpression
        || parent instanceof KtParenthesizedExpression) {
      parent = parent.getParent();
    }
    return callTaking(parent);
  }

  public static @Nullable KtExpression lastStatement(KtBlockExpression block) {
    List<KtExpression> statements = block.getStatements();
    return statements.isEmpty() ? null : statements.get(statements.size() - 1);
  }

  public static KtExpression furthest(
      KtExpression start, Function<KtExpression, @Nullable KtExpression> step) {
    KtExpression current = start;
    KtExpression next = step.apply(current);
    while (next != null) {
      current = next;
      next = step.apply(current);
    }
    return current;
  }

  public static boolean isNullLiteral(@Nullable PsiElement element) {
    return element instanceof KtConstantExpression && "null".equals(element.getText());
  }

  public static boolean isOperation(@Nullable PsiElement element, IElementType operator) {
    return element instanceof KtBinaryExpression binary && binary.getOperationToken() == operator;
  }
}
