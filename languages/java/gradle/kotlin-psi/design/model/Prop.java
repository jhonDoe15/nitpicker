package nitpicker.kotlinpsi.design.model;

import nitpicker.kotlinpsi.design.syntax.Modifiers;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNamedDeclaration;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtTypeReference;

public final class Prop {
  public final String name;
  public final Owner owner;
  public final KtNamedDeclaration psi;
  public final @Nullable KtTypeReference type;
  public final @Nullable KtExpression init;
  public final Modifiers modifiers;
  public final boolean isVar;
  public final boolean field;
  private @Nullable Fun getter;

  public Prop(Owner owner, KtParameter psi) {
    this.name = psi.getName();
    this.owner = owner;
    this.psi = psi;
    this.type = psi.getTypeReference();
    this.init = psi.getDefaultValue();
    this.modifiers = Modifiers.of(psi);
    this.isVar = psi.isMutable();
    this.field = true;
  }

  public Prop(Owner owner, KtProperty psi, boolean field) {
    this.name = psi.getName();
    this.owner = owner;
    this.psi = psi;
    this.type = psi.getTypeReference();
    this.init = psi.getInitializer();
    this.modifiers = Modifiers.of(psi);
    this.isVar = psi.isVar();
    this.field = field;
  }

  public boolean constructorParameter() {
    return psi instanceof KtParameter;
  }

  public @Nullable KtExpression delegate() {
    return psi instanceof KtProperty property ? property.getDelegateExpression() : null;
  }

  public @Nullable KtExpression source() {
    return init != null ? init : delegate();
  }

  public @Nullable Fun getter() {
    return getter;
  }

  public void expose(Fun accessor) {
    this.getter = accessor;
    owner.funs.add(accessor);
  }
}
