package nitpicker.kotlinpsi.facts.launches;

import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtDestructuringDeclarationEntry;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedDeclaration;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtValueArgumentName;
import org.jetbrains.kotlin.psi.psiUtil.KtPsiUtilKt;

final class ResourceUse {
  private ResourceUse() {}

  static @Nullable String firstIn(KtLambdaExpression task, Set<String> names) {
    PsiElement body = task.getBodyExpression();
    if (redeclares(body, names)) {
      return null;
    }
    return PsiTreeUtil.findChildrenOfType(body, KtNameReferenceExpression.class).stream()
        .filter(reference -> isResource(reference, task, names))
        .map(KtNameReferenceExpression::getReferencedName)
        .findFirst()
        .orElse(null);
  }

  private static boolean redeclares(PsiElement body, Set<String> names) {
    return PsiTreeUtil.findChildrenOfAnyType(
            body, KtParameter.class, KtProperty.class, KtDestructuringDeclarationEntry.class)
        .stream()
        .map(KtNamedDeclaration::getName)
        .anyMatch(names::contains);
  }

  private static boolean isResource(
      KtNameReferenceExpression reference, KtLambdaExpression task, Set<String> names) {
    String name = reference.getReferencedName();
    if (!names.contains(name)
        || reference.getParent() instanceof KtValueArgumentName
        || KtPsiUtilKt.getQualifiedExpressionForSelector(reference) != null) {
      return false;
    }
    return !"it".equals(name)
        || task.equals(PsiTreeUtil.getParentOfType(reference, KtLambdaExpression.class));
  }
}
