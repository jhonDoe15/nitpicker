package nitpicker.kotlinpsi.design.value;

import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtArrayAccessExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;

final class Mutations {
  private static final Set<String> COLLECTIONS =
      Set.of(
          "sort", "shuffle", "reverse", "fill", "swap", "rotate", "addAll", "replaceAll", "copy");
  private static final Set<String> HOLDERS = Set.of("Collections", "java.util.Collections");
  private static final Map<Object, String> OPERATORS =
      Map.of(KtTokens.PLUSEQ, "plusAssign", KtTokens.MINUSEQ, "minusAssign");

  private final Ctx ctx;
  private final Locals locals;
  private final ScopeCalls scopes;

  Mutations(Ctx ctx, Locals locals) {
    this.ctx = ctx;
    this.locals = locals;
    this.scopes = new ScopeCalls(ctx);
  }

  @Nullable
  String of(KtExpression value) {
    String direct = changeOf(value);
    if (direct != null) {
      return direct;
    }
    KtExpression top = ScopeCalls.climb(value);
    return top.getParent() instanceof KtProperty local
            && local.isLocal()
            && !locals.reassigned(local)
        ? firstChange(local)
        : null;
  }

  private @Nullable String firstChange(KtProperty local) {
    for (KtNameReferenceExpression reference : locals.references(local)) {
      String change = changeOf(reference);
      if (change != null) {
        return change;
      }
    }
    return null;
  }

  private @Nullable String changeOf(KtExpression value) {
    String scoped = scopes.change(value);
    return scoped != null ? scoped : changeAround(ScopeCalls.climb(value));
  }

  private @Nullable String changeAround(KtExpression top) {
    PsiElement parent = top.getParent();
    if (parent instanceof KtQualifiedExpression qualified) {
      return qualified.getSelectorExpression() instanceof KtCallExpression call
          ? scopes.mutator(call)
          : null;
    }
    if (parent instanceof KtArrayAccessExpression access) {
      return assigned(access) ? "assign" : null;
    }
    if (parent instanceof KtBinaryExpression binary) {
      return binary.getLeft() == top ? OPERATORS.get(binary.getOperationToken()) : null;
    }
    return collectionsChange(top);
  }

  private static boolean assigned(KtArrayAccessExpression access) {
    return access.getParent() instanceof KtBinaryExpression binary
        && Ps.assignment(binary)
        && binary.getLeft() == access;
  }

  private @Nullable String collectionsChange(KtExpression top) {
    KtCallExpression call = ScopeCalls.takingFirst(top);
    if (call == null) {
      return null;
    }
    String name = String.valueOf(Ps.name(call));
    return COLLECTIONS.contains(name) && fromCollections(call, name) ? name : null;
  }

  private boolean fromCollections(KtCallExpression call, String name) {
    KtExpression receiver = Ps.receiverOf(call);
    if (receiver != null) {
      return HOLDERS.contains(receiver.getText());
    }
    String imported = ctx.sourceOf(call).imports.get(name);
    return imported != null && imported.startsWith("java.util.Collections.");
  }
}
