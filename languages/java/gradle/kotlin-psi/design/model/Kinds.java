package nitpicker.kotlinpsi.design.model;

import java.util.Set;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtNamedFunction;

public final class Kinds {
  private static final Set<String> VALUE_METHODS = Set.of("equals", "hashCode", "toString");
  private static final String CLASS = "class";
  private static final String DATA = "data";
  private static final String INTERFACE = "interface";

  private Kinds() {}

  public static String of(Owner owner) {
    if (owner.psi == null) {
      return "module";
    }
    if (owner.psi instanceof KtClass type && type.isInterface()) {
      return INTERFACE;
    }
    if (!owner.cases.isEmpty() || (owner.psi instanceof KtClass type && type.isEnum())) {
      return "enum";
    }
    boolean data = owner.psi instanceof KtClass type && type.isData();
    return data || !behaves(owner.psi) ? DATA : CLASS;
  }

  private static boolean behaves(KtClassOrObject psi) {
    for (KtDeclaration declaration : psi.getDeclarations()) {
      if (declaration instanceof KtNamedFunction function
          && !VALUE_METHODS.contains(function.getName())) {
        return true;
      }
    }
    return false;
  }

  public static boolean valueLike(Owner owner) {
    return Set.of(CLASS, DATA).contains(of(owner));
  }

  public static boolean usable(Owner owner) {
    return Set.of(CLASS, DATA, INTERFACE).contains(of(owner));
  }
}
