package nitpicker.kotlinpsi.design;

import java.util.Set;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtAnnotated;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;

final class Entries {
  private static final Set<String> VALUE_METHODS = Set.of("toString", "equals", "hashCode");

  private Entries() {}

  static boolean of(Fun function) {
    Owner owner = function.owner;
    if (function.constructor()) {
      return annotated(owner.psi);
    }
    if (function.modifiers.isOverride()) {
      return !VALUE_METHODS.contains(function.name);
    }
    boolean main = "main".equals(function.name) && (owner.module() || owner.object());
    return main || annotated(function.psi) || annotated(propertyOf(function));
  }

  private static @Nullable KtProperty propertyOf(Fun function) {
    return function.psi instanceof KtPropertyAccessor accessor ? accessor.getProperty() : null;
  }

  private static boolean annotated(@Nullable KtAnnotated declaration) {
    return declaration != null && !declaration.getAnnotationEntries().isEmpty();
  }
}
