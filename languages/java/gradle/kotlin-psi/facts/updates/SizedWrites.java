package nitpicker.kotlinpsi.facts.updates;

import java.util.regex.Pattern;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtArrayAccessExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableReferenceExpression;
import org.jetbrains.kotlin.psi.KtDestructuringDeclarationEntry;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;

public final class SizedWrites {
  private static final Pattern CHANGING =
      Pattern.compile("(add|put|offer|push|insert|compute|merge|plusAssign|apply|also|set).*");
  private static final Pattern THIS = Pattern.compile("^this(?:@\\w+)?\\??\\.");

  private SizedWrites() {}

  public static boolean after(KtExpression check, String name) {
    PsiElement scope = PsiTreeUtil.getParentOfType(check, KtNamedFunction.class);
    int end = check.getTextRange().getEndOffset();
    return PsiTreeUtil.findChildrenOfType(
            scope == null ? check.getContainingFile() : scope, PsiElement.class)
        .stream()
        .anyMatch(element -> element.getTextRange().getStartOffset() >= end && writes(element, name));
  }

  private static boolean writes(PsiElement element, String name) {
    if (element instanceof KtBinaryExpression assignment) {
      return KtTokens.ALL_ASSIGNMENTS.contains(assignment.getOperationToken())
          && names(target(assignment.getLeft()), name);
    }
    if (element instanceof KtProperty property) {
      return name.equals(property.getName());
    }
    if (element instanceof KtDestructuringDeclarationEntry entry) {
      return name.equals(entry.getName());
    }
    if (element instanceof KtCallableReferenceExpression reference) {
      return names(reference.getReceiverExpression(), name)
          && changes(reference.getCallableReference().getText());
    }
    return element instanceof KtQualifiedExpression qualified
        && names(qualified.getReceiverExpression(), name)
        && qualified.getSelectorExpression() instanceof KtCallExpression call
        && call.getCalleeExpression() != null
        && changes(call.getCalleeExpression().getText());
  }

  private static @Nullable KtExpression target(@Nullable KtExpression written) {
    return written instanceof KtArrayAccessExpression access
        ? access.getArrayExpression()
        : written;
  }

  private static boolean names(@Nullable KtExpression expression, String name) {
    return expression != null && name.equals(THIS.matcher(expression.getText()).replaceFirst(""));
  }

  private static boolean changes(String method) {
    return CHANGING.matcher(method).matches();
  }
}
