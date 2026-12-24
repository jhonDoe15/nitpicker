package nitpicker.kotlinpsi.facts.locking;

import static nitpicker.kotlinpsi.syntax.Psi.annotationNames;

import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;

final class LockedFunctions {
  private LockedFunctions() {}

  static boolean isSynchronized(PsiElement element) {
    KtDeclarationWithBody owner = around(element);
    return owner != null && annotationNames(owner).contains("Synchronized");
  }

  static @Nullable KtDeclarationWithBody around(PsiElement element) {
    return PsiTreeUtil.getParentOfType(element, KtNamedFunction.class, KtPropertyAccessor.class);
  }
}
