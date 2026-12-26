package nitpicker.kotlinpsi.design.collect;

import java.util.Set;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Kinds;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Conditions;
import nitpicker.kotlinpsi.design.syntax.Ps;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtPostfixExpression;

public final class Collaborators {
  private static final Set<String> WITH_IDENTITY = Set.of("class", "interface");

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
    return value.getParent() instanceof KtDotQualifiedExpression question
        && question.getSelectorExpression() instanceof KtCallExpression call
        && !"equals".equals(Ps.name(call));
  }

  private static boolean asserted(PsiElement e) {
    return e instanceof KtPostfixExpression postfix
        && postfix.getOperationToken() == KtTokens.EXCLEXCL;
  }

  private boolean collaborator(Prop prop) {
    boolean replaced = prop.isVar || prop.delegate() != null || prop.getter() != null;
    Owner type = replaced ? null : ctx.typer.propType(prop).owner;
    return type != null
        && WITH_IDENTITY.contains(Kinds.of(type))
        && !inlined(type)
        && ctx.members.funs(type, "equals").stream().noneMatch(Collaborators::equality);
  }

  private static boolean inlined(Owner type) {
    return type.has(KtTokens.VALUE_KEYWORD) || type.has(KtTokens.INLINE_KEYWORD);
  }

  private static boolean equality(Fun function) {
    return function.params.size() == 1;
  }
}
