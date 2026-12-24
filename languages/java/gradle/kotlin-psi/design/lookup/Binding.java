package nitpicker.kotlinpsi.design.lookup;

import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;

public sealed interface Binding {
  default @Nullable PsiElement local() {
    return this instanceof Local local ? local.declaration() : null;
  }

  default @Nullable Prop field() {
    return this instanceof Field field && !field.ofReceiver() ? field.prop() : null;
  }

  record Local(PsiElement declaration) implements Binding {}

  record Field(Prop prop, boolean ofReceiver) implements Binding {}

  record Type(Owner owner) implements Binding {}

  enum Unknown implements Binding {
    INSTANCE
  }
}
