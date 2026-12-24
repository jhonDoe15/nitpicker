package nitpicker.kotlinpsi.design.value;

import java.util.Collection;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtUnaryExpression;
import org.jetbrains.kotlin.psi.KtUserType;

final class Locals {
  private static final Set<Object> COUNTS = Set.of(KtTokens.PLUSPLUS, KtTokens.MINUSMINUS);

  private final Ctx ctx;
  private final Fun function;

  Locals(Ctx ctx, Fun function) {
    this.ctx = ctx;
    this.function = function;
  }

  boolean reassigned(KtProperty local) {
    return local.isVar() && references(local).stream().anyMatch(Locals::assigned);
  }

  private static boolean assigned(KtNameReferenceExpression reference) {
    PsiElement parent = reference.getParent();
    while (parent instanceof KtParenthesizedExpression) {
      parent = parent.getParent();
    }
    if (parent instanceof KtBinaryExpression binary) {
      return Ps.assignment(binary) && Ps.parens(binary.getLeft()) == reference;
    }
    return parent instanceof KtUnaryExpression unary && COUNTS.contains(unary.getOperationToken());
  }

  List<KtNameReferenceExpression> references(KtProperty local) {
    return function.roots.stream()
        .flatMap(root -> namesIn(root).stream())
        .filter(reference -> refersTo(reference, local))
        .toList();
  }

  private static Collection<KtNameReferenceExpression> namesIn(PsiElement root) {
    return PsiTreeUtil.findChildrenOfType(root, KtNameReferenceExpression.class);
  }

  private boolean refersTo(KtNameReferenceExpression reference, KtProperty local) {
    return reference.getReferencedName().equals(local.getName())
        && plain(reference)
        && ctx.bindings.bind(reference).local() == local;
  }

  private static boolean plain(KtNameReferenceExpression reference) {
    PsiElement parent = reference.getParent();
    if (parent instanceof KtQualifiedExpression qualified) {
      return qualified.getSelectorExpression() != reference;
    }
    return !(parent instanceof KtCallExpression || parent instanceof KtUserType);
  }
}
