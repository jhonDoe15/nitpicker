package nitpicker.kotlinpsi.design.collect;

import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Kinds;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.model.Ty;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Conditions;
import nitpicker.kotlinpsi.design.syntax.Ps;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.*;

public final class Collaborators {
  private final Ctx ctx;

  public Collaborators(Ctx ctx) {
    this.ctx = ctx;
  }

  public boolean decides(Prop prop, KtExpression read) {
    return Conditions.decided(read) && !(asksObject(read) && collaborator(prop));
  }

  private static boolean asksObject(KtExpression read) {
    PsiElement value = read;
    while (value.getParent() instanceof KtParenthesizedExpression || asserted(value.getParent())) {
      value = value.getParent();
    }
    if (!(value.getParent() instanceof KtDotQualifiedExpression)) {
      return false;
    }
    KtDotQualifiedExpression question = (KtDotQualifiedExpression) value.getParent();
    return question.getReceiverExpression() == value
        && question.getSelectorExpression() instanceof KtCallExpression
        && !"equals".equals(Ps.name((KtCallExpression) question.getSelectorExpression()));
  }

  private static boolean asserted(PsiElement e) {
    return e instanceof KtPostfixExpression
        && ((KtPostfixExpression) e).getOperationToken() == KtTokens.EXCLEXCL;
  }

  private boolean collaborator(Prop prop) {
    boolean kept = !prop.isVar && prop.delegate() == null && prop.getter() == null;
    Ty type = kept ? ctx.typer.propType(prop) : Ty.UNKNOWN;
    if (!type.project() || type.owner.module() || inlined(type.owner)) {
      return false;
    }
    String kind = Kinds.of(type.owner);
    return (kind.equals("class") || kind.equals("interface"))
        && ctx.members.funs(type.owner, "equals").stream().noneMatch(Collaborators::equality);
  }

  private static boolean inlined(Owner owner) {
    return owner.psi.hasModifier(KtTokens.VALUE_KEYWORD) || owner.psi.hasModifier(KtTokens.INLINE_KEYWORD);
  }

  private static boolean equality(Fun function) {
    return function.params.size() == 1;
  }
}
