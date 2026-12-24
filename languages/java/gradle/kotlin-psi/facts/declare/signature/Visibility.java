package nitpicker.kotlinpsi.facts.declare.signature;

import java.util.ArrayList;
import java.util.List;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtModifierListOwner;

public final class Visibility {
  public static final String KEY = "visibility";
  public static final String PUBLIC = "public";
  public static final String PRIVATE = "private";
  private static final String INTERNAL = "internal";

  private Visibility() {}

  public static String of(KtModifierListOwner owner) {
    if (owner.hasModifier(KtTokens.PRIVATE_KEYWORD)) {
      return PRIVATE;
    }
    return owner.hasModifier(KtTokens.INTERNAL_KEYWORD) ? INTERNAL : PUBLIC;
  }

  public static String ofMember(KtModifierListOwner owner) {
    String visibility = of(owner);
    return !PRIVATE.equals(visibility) && owner.hasModifier(KtTokens.PROTECTED_KEYWORD)
        ? "protected"
        : visibility;
  }

  public static String effective(String own, @Nullable Frame frame) {
    List<Object> all = new ArrayList<>(List.of(own));
    for (Frame scope = frame; scope != null; scope = scope.parent()) {
      if (Frames.CLASS.equals(scope.kind())) {
        all.add(scope.data().get(KEY));
      }
    }
    if (all.contains(PRIVATE)) {
      return PRIVATE;
    }
    return all.contains(INTERNAL) ? INTERNAL : PUBLIC;
  }
}
