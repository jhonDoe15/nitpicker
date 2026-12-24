package nitpicker.kotlinpsi.design.judge;

import nitpicker.kotlinpsi.design.declare.Mutables;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;

public final class Owned {
  private Owned() {}

  public static boolean mutable(Ctx ctx, Prop prop) {
    boolean created = prop.field && Mutables.created(prop);
    return created && (!prop.isVar || onlyMutableAssigned(ctx, prop));
  }

  private static boolean onlyMutableAssigned(Ctx ctx, Prop prop) {
    PsiElement scope = prop.owner.psi == null ? prop.owner.source.psi : prop.owner.psi;
    for (KtBinaryExpression binary :
        PsiTreeUtil.findChildrenOfType(scope, KtBinaryExpression.class)) {
      if (assigns(ctx, binary, prop) && !replacesWithMutable(binary, prop)) {
        return false;
      }
    }
    return true;
  }

  private static boolean replacesWithMutable(KtBinaryExpression assignment, Prop prop) {
    return assignment.getOperationToken() == KtTokens.EQ
        && Mutables.created(prop.owner.source, assignment.getRight());
  }

  private static boolean assigns(Ctx ctx, KtBinaryExpression expression, Prop prop) {
    if (!Ps.assignment(expression)) {
      return false;
    }
    KtExpression left = Ps.parens(expression.getLeft());
    if (left instanceof KtNameReferenceExpression name) {
      return ctx.bindings.bind(name).field() == prop;
    }
    return left instanceof KtDotQualifiedExpression dot && onThis(dot, prop);
  }

  private static boolean onThis(KtDotQualifiedExpression dot, Prop prop) {
    return Ps.parens(dot.getReceiverExpression()) instanceof KtThisExpression
        && dot.getSelectorExpression() instanceof KtNameReferenceExpression selector
        && prop.name.equals(selector.getReferencedName());
  }
}
