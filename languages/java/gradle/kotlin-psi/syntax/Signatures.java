package nitpicker.kotlinpsi.syntax;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtSuperTypeListEntry;
import org.jetbrains.kotlin.psi.KtTypeParameter;

public final class Signatures {
  private Signatures() {}

  public static @Nullable List<Object> typeBounds(List<KtTypeParameter> parameters) {
    List<Object> bounds = new ArrayList<>();
    for (KtTypeParameter parameter : parameters) {
      bounds.add(m("name", parameter.getName(), "bound", clip(parameter.getExtendsBound())));
    }
    return bounds.isEmpty() ? null : bounds;
  }

  public static @Nullable List<Object> genericSupers(KtClassOrObject klass) {
    List<Object> texts = new ArrayList<>();
    for (KtSuperTypeListEntry entry : klass.getSuperTypeListEntries()) {
      String type = entry.getTypeReference().getText();
      if (type.contains("<")) {
        texts.add(type);
      }
    }
    return texts.isEmpty() ? null : texts;
  }

  public static List<Object> parameterTypes(KtNamedFunction function) {
    List<Object> types = new ArrayList<>();
    for (KtParameter parameter : function.getValueParameters()) {
      types.add(m("type", clip(parameter.getTypeReference()), "vararg", parameter.isVarArg()));
    }
    return types;
  }
}
