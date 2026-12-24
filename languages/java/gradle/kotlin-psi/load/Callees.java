package nitpicker.kotlinpsi.load;

import java.util.ArrayList;
import java.util.List;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtObjectDeclaration;

final class Callees {
  private Callees() {}

  static @Nullable KtNamedFunction resolve(KtCallExpression call, String name) {
    for (PsiElement scope = call.getParent(); scope != null; scope = scope.getParent()) {
      KtNamedFunction found =
          scope instanceof KtClassOrObject owner ? among(declarationsOf(owner), call, name) : null;
      if (found != null) {
        return found;
      }
    }
    return among(call.getContainingKtFile().getDeclarations(), call, name);
  }

  private static List<KtDeclaration> declarationsOf(KtClassOrObject owner) {
    List<KtDeclaration> declarations = new ArrayList<>(owner.getDeclarations());
    if (owner instanceof KtClass type) {
      for (KtObjectDeclaration companion : type.getCompanionObjects()) {
        declarations.addAll(companion.getDeclarations());
      }
    }
    return declarations;
  }

  private static @Nullable KtNamedFunction among(
      List<KtDeclaration> declarations, KtCallExpression call, String name) {
    for (KtDeclaration declaration : declarations) {
      if (declaration instanceof KtNamedFunction function
          && name.equals(function.getName())
          && function.getReceiverTypeReference() == null
          && Fits.fits(call.getValueArguments(), function.getValueParameters())) {
        return function;
      }
    }
    return null;
  }
}
