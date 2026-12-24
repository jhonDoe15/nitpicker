package nitpicker.kotlinpsi.design.lookup;

import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableDeclaration;
import org.jetbrains.kotlin.psi.KtDestructuringDeclarationEntry;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtTypeProjection;
import org.jetbrains.kotlin.psi.KtTypeReference;
import org.jetbrains.kotlin.psi.KtUserType;

public final class Elements {
  private static final Set<String> COLLECTIONS =
      Set.of(
          "List",
          "MutableList",
          "Set",
          "MutableSet",
          "Collection",
          "MutableCollection",
          "Iterable",
          "MutableIterable",
          "Sequence",
          "ArrayList",
          "LinkedList",
          "HashSet",
          "LinkedHashSet",
          "TreeSet",
          "ArrayDeque",
          "Array");

  private Elements() {}

  public static @Nullable KtTypeReference typeIn(@Nullable PsiElement declaration) {
    if (!(declaration instanceof KtCallableDeclaration callable)
        || declaration instanceof KtDestructuringDeclarationEntry) {
      return null;
    }
    KtTypeReference declared = callable.getTypeReference();
    if (declared != null) {
      return Ps.typeElement(declared) instanceof KtUserType type
              && COLLECTIONS.contains(type.getReferencedName())
          ? only(type.getTypeArguments())
          : null;
    }
    return declaration instanceof KtProperty property
            && Ps.parens(property.getInitializer()) instanceof KtCallExpression call
        ? only(call.getTypeArguments())
        : null;
  }

  private static @Nullable KtTypeReference only(List<KtTypeProjection> arguments) {
    return arguments.size() == 1 ? arguments.get(0).getTypeReference() : null;
  }
}
