package nitpicker.kotlinpsi.facts.names;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.Map;
import java.util.Objects;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtAnonymousInitializer;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtProperty;

public final class EnclosingName {
  private EnclosingName() {}

  public static String of(@Nullable Frame frame, PsiElement element) {
    Frame function = Frames.nearest(frame, Frames.FUNCTION);
    Object name = function == null ? propertyAround(element) : function.data().get("name");
    return Stream.of(Frames.ownerOf(frame), name)
        .filter(Objects::nonNull)
        .map(Object::toString)
        .collect(Collectors.joining("."));
  }

  public static Map<String, Object> partsOf(@Nullable Frame frame) {
    Frame function = Frames.nearest(frame, Frames.FUNCTION);
    return m(
        "owner",
        Frames.ownerOf(frame),
        "function",
        function == null ? Frames.CONSTRUCTOR : function.data().get("name"));
  }

  private static @Nullable String propertyAround(PsiElement element) {
    PsiElement holder = holderOf(element);
    while (holder instanceof KtProperty property && property.isLocal()) {
      holder = holderOf(holder);
    }
    return holder instanceof KtProperty property ? property.getName() : null;
  }

  private static @Nullable PsiElement holderOf(PsiElement element) {
    return PsiTreeUtil.getParentOfType(
        element, KtClassOrObject.class, KtAnonymousInitializer.class, KtProperty.class);
  }
}
