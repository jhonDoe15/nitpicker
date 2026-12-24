package nitpicker.kotlinpsi.facts.updates;

import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.Collection;
import java.util.List;
import nitpicker.kotlinpsi.facts.names.LocalNames;
import nitpicker.kotlinpsi.facts.tree.Assignments;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtDestructuringDeclarationEntry;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtUnaryExpression;

final class Writes {

  private Writes() {}

  static @Nullable String assignedName(KtBinaryExpression expression) {
    return Assignments.isAssignment(expression)
            && expression.getLeft() instanceof KtNameReferenceExpression
        ? nameOf(expression.getLeft())
        : null;
  }

  static List<Object> in(PsiElement statement) {
    Collection<PsiElement> writes =
        PsiTreeUtil.findChildrenOfAnyType(
            statement,
            KtBinaryExpression.class,
            KtUnaryExpression.class,
            KtDestructuringDeclarationEntry.class);
    return LocalNames.sorted(writes.stream().map(Writes::writtenName));
  }

  private static @Nullable String writtenName(PsiElement write) {
    if (write instanceof KtBinaryExpression binary) {
      return assignedName(binary);
    }
    if (write instanceof KtUnaryExpression unary) {
      return Assignments.isStep(unary) ? nameOf(unary.getBaseExpression()) : null;
    }
    return ((KtDestructuringDeclarationEntry) write).getName();
  }
}
