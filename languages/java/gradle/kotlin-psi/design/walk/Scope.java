package nitpicker.kotlinpsi.design.walk;

import java.util.Set;
import nitpicker.kotlinpsi.design.lookup.Binding;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.model.Ty;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtIsExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;

final class Scope {
  private static final Set<Object> EQUALITIES =
      Set.of(KtTokens.EQEQ, KtTokens.EXCLEQ, KtTokens.EQEQEQ, KtTokens.EXCLEQEQEQ);

  record Value(Object id, Ty type, int parameter) {}

  final Ctx ctx;
  final Fun function;

  Scope(Ctx ctx, Fun function) {
    this.ctx = ctx;
    this.function = function;
  }

  static boolean neutral(KtNameReferenceExpression reference) {
    PsiElement parent = reference.getParent();
    while (parent instanceof KtParenthesizedExpression) {
      parent = parent.getParent();
    }
    return parent instanceof KtIsExpression
        || (parent instanceof KtBinaryExpression binary
            && EQUALITIES.contains(binary.getOperationToken())
            && (isNull(binary.getLeft()) || isNull(binary.getRight())));
  }

  private static boolean isNull(@Nullable KtExpression expression) {
    return Shapes.isNullLiteral(Ps.parens(expression));
  }

  int parameterOf(@Nullable KtExpression expression) {
    return Ps.parens(expression) instanceof KtNameReferenceExpression name
        ? function.indexOf(ctx.bindings.bind(name).local())
        : -1;
  }

  @Nullable
  Prop thisField(@Nullable KtExpression expression) {
    return Ps.strip(expression) instanceof KtDotQualifiedExpression dot
            && Ps.strip(dot.getReceiverExpression()) instanceof KtThisExpression self
            && dot.getSelectorExpression() instanceof KtNameReferenceExpression selector
            && ctx.typer.typeOf(self).owner == function.owner
        ? ctx.members.prop(function.owner, selector.getReferencedName())
        : null;
  }

  @Nullable
  Value value(KtExpression expression) {
    KtExpression e = Ps.strip(expression);
    if (!(e instanceof KtNameReferenceExpression name)) {
      return fieldValue(thisField(e));
    }
    Binding binding = ctx.bindings.bind(name);
    PsiElement declaration = binding.local();
    return declaration == null
        ? fieldValue(binding.field())
        : new Value(declaration, ctx.typer.localType(declaration), function.indexOf(declaration));
  }

  private @Nullable Value fieldValue(@Nullable Prop field) {
    return field == null ? null : new Value(field, ctx.typer.propType(field), -1);
  }

  boolean escapes(PsiElement node) {
    PsiElement p = node.getParent();
    while (p != function.psi) {
      if (separate(p)) {
        return true;
      }
      p = p.getParent();
    }
    return false;
  }

  private boolean separate(PsiElement p) {
    if (p instanceof KtLambdaExpression lambda) {
      return !ctx.lambdas.transparent(lambda);
    }
    return p instanceof KtNamedFunction || p instanceof KtClassOrObject;
  }
}
