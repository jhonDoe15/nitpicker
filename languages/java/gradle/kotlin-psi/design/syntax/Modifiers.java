package nitpicker.kotlinpsi.design.syntax;

import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtModifierListOwner;

public record Modifiers(boolean isPrivate, boolean isProtected, boolean isOverride) {
  public static final Modifiers NONE = new Modifiers(false, false, false);

  public static Modifiers of(KtModifierListOwner owner) {
    return new Modifiers(
        owner.hasModifier(KtTokens.PRIVATE_KEYWORD),
        owner.hasModifier(KtTokens.PROTECTED_KEYWORD),
        owner.hasModifier(KtTokens.OVERRIDE_KEYWORD));
  }

  public boolean hidden() {
    return isPrivate || isProtected;
  }
}
