package nitpicker.kotlinpsi.facts.names;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Objects;
import java.util.stream.Stream;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtDestructuringDeclarationEntry;
import org.jetbrains.kotlin.psi.KtNamedDeclaration;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;

public final class LocalNames {
  private LocalNames() {}

  public static List<Object> of(@Nullable PsiElement scope) {
    Collection<KtNamedDeclaration> declared =
        PsiTreeUtil.findChildrenOfAnyType(
            scope, KtParameter.class, KtDestructuringDeclarationEntry.class, KtProperty.class);
    return sorted(
        declared.stream()
            .filter(local -> !(local instanceof KtProperty property) || property.isLocal())
            .map(KtNamedDeclaration::getName));
  }

  public static List<Object> properties(@Nullable PsiElement scope) {
    return sorted(
        PsiTreeUtil.findChildrenOfType(scope, KtProperty.class).stream()
            .filter(KtProperty::isLocal)
            .map(KtProperty::getName));
  }

  public static List<Object> sorted(Stream<String> names) {
    return new ArrayList<>(names.filter(Objects::nonNull).distinct().sorted().toList());
  }
}
