package nitpicker.kotlinpsi.facts.names;

import java.util.List;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableDeclaration;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtFunction;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtTypeReference;
import org.jetbrains.kotlin.psi.psiUtil.KtPsiUtilKt;

public final class Symbols {
  private Symbols() {}

  public static @Nullable String typeOf(PsiElement place, String name) {
    KtCallableDeclaration declared = resolve(place, name);
    return declared == null ? null : declaredType(declared);
  }

  public static @Nullable KtCallableDeclaration resolve(PsiElement place, String name) {
    KtCallableDeclaration found = null;
    PsiElement child = place;
    while (found == null && !(child instanceof KtFile)) {
      PsiElement scope = child.getParent();
      found = declaredIn(scope, child, name);
      child = scope;
    }
    return found;
  }

  public static @Nullable String calleeType(KtCallExpression call) {
    String name = Invocations.calleeName(call);
    return name == null ? null : "call:" + name;
  }

  private static @Nullable KtCallableDeclaration declaredIn(
      PsiElement scope, PsiElement before, String name) {
    if (scope instanceof KtBlockExpression block) {
      return localProperty(block, before, name);
    }
    if (scope instanceof KtFunctionLiteral || scope instanceof KtNamedFunction) {
      return named(((KtFunction) scope).getValueParameters(), name);
    }
    if (scope instanceof KtForExpression loop) {
      return named(List.of(loop.getLoopParameter()), name);
    }
    if (scope instanceof KtClassOrObject klass) {
      return member(klass, name);
    }
    return scope instanceof KtFile file ? property(file.getDeclarations(), name) : null;
  }

  private static @Nullable KtCallableDeclaration localProperty(
      KtBlockExpression block, PsiElement before, String name) {
    return block.getStatements().stream()
        .takeWhile(statement -> statement.getTextOffset() < before.getTextOffset())
        .filter(statement -> statement instanceof KtProperty)
        .map(KtProperty.class::cast)
        .filter(property -> name.equals(property.getName()))
        .reduce((earlier, later) -> later)
        .orElse(null);
  }

  private static @Nullable KtCallableDeclaration named(List<KtParameter> parameters, String name) {
    for (KtParameter parameter : parameters) {
      if (name.equals(parameter.getName())) {
        return parameter;
      }
    }
    return null;
  }

  private static @Nullable KtCallableDeclaration member(KtClassOrObject klass, String name) {
    KtCallableDeclaration parameter =
        named(
            klass.getPrimaryConstructorParameters().stream()
                .filter(KtParameter::hasValOrVar)
                .toList(),
            name);
    return parameter == null ? property(klass.getDeclarations(), name) : parameter;
  }

  private static @Nullable KtCallableDeclaration property(
      List<KtDeclaration> declarations, String name) {
    for (KtDeclaration declaration : declarations) {
      if (declaration instanceof KtProperty property && name.equals(property.getName())) {
        return property;
      }
    }
    return null;
  }

  private static @Nullable String declaredType(KtCallableDeclaration declared) {
    if (declared.getTypeReference() != null && !isLoopParameter(declared)) {
      return typeText(declared.getTypeReference());
    }
    KtCallExpression source =
        declared instanceof KtProperty property && property.hasInitializer()
            ? KtPsiUtilKt.getPossiblyQualifiedCallExpression(property.getInitializer())
            : null;
    return source == null ? null : calleeType(source);
  }

  private static boolean isLoopParameter(KtCallableDeclaration declared) {
    return declared instanceof KtParameter parameter && parameter.isLoopParameter();
  }

  private static String typeText(KtTypeReference reference) {
    String text = reference.getText().replaceAll("\\s+", "");
    int generic = text.indexOf('<');
    String plain = generic < 0 ? text : text.substring(0, generic);
    return plain.endsWith("?") ? plain.substring(0, plain.length() - 1) : plain;
  }
}
