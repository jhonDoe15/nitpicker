package nitpicker.kotlinpsi.facts.tree;

import java.util.HashSet;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.name.Name;
import org.jetbrains.kotlin.psi.KtAnnotatedExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtClassInitializer;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtImportDirective;
import org.jetbrains.kotlin.psi.KtLabeledExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtSecondaryConstructor;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.resolve.ImportPath;

public final class Trees {
  private static final Set<Object> SHORT_CIRCUITS =
      Set.of(KtTokens.ANDAND, KtTokens.OROR, KtTokens.ELVIS);

  private Trees() {}

  public static boolean isBoundary(PsiElement element) {
    return element instanceof KtNamedFunction
        || element instanceof KtClassOrObject
        || element instanceof KtFile
        || element instanceof KtPropertyAccessor
        || element instanceof KtSecondaryConstructor;
  }

  public static @Nullable KtDeclaration bodyOwner(PsiElement element) {
    return PsiTreeUtil.getParentOfType(
        element,
        KtNamedFunction.class,
        KtPropertyAccessor.class,
        KtClassInitializer.class,
        KtSecondaryConstructor.class);
  }

  public static boolean mentions(@Nullable PsiElement element, Set<String> names) {
    return PsiTreeUtil.collectElementsOfType(element, KtNameReferenceExpression.class).stream()
        .anyMatch(reference -> names.contains(reference.getReferencedName()));
  }

  public static @Nullable KtExpression soleStatement(@Nullable KtExpression body) {
    if (!(body instanceof KtBlockExpression block)) {
      return body;
    }
    List<KtExpression> statements = block.getStatements();
    return statements.size() == 1 ? statements.get(0) : null;
  }

  public static boolean isShortCircuit(KtBinaryExpression expression) {
    return SHORT_CIRCUITS.contains(expression.getOperationToken());
  }

  public static @Nullable KtExpression withoutThis(KtExpression expression) {
    return expression instanceof KtQualifiedExpression qualified
            && qualified.getReceiverExpression() instanceof KtThisExpression
        ? qualified.getSelectorExpression()
        : expression;
  }

  public static @Nullable KtExpression selectedIn(KtExpression expression) {
    return expression instanceof KtQualifiedExpression qualified
        ? qualified.getSelectorExpression()
        : expression;
  }

  public static PsiElement outermost(PsiElement element) {
    PsiElement current = element;
    while (current.getParent() instanceof KtLabeledExpression
        || current.getParent() instanceof KtAnnotatedExpression
        || current.getParent() instanceof KtParenthesizedExpression) {
      current = current.getParent();
    }
    return current;
  }

  public static Set<String> withAliases(KtFile file, Set<String> declared) {
    Set<String> names = new HashSet<>(declared);
    for (KtImportDirective directive : file.getImportDirectives()) {
      ImportPath path = directive.getImportPath();
      Name alias = path.getAlias();
      if (alias != null && declared.contains(path.getFqName().shortName().asString())) {
        names.add(alias.asString());
      }
    }
    return names;
  }
}
