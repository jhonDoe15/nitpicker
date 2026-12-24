package nitpicker.kotlinpsi.design.model;

import java.util.ArrayList;
import java.util.List;
import nitpicker.kotlinpsi.design.syntax.Modifiers;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtPrimaryConstructor;
import org.jetbrains.kotlin.psi.KtSecondaryConstructor;
import org.jetbrains.kotlin.psi.KtTypeReference;

public final class Fun {
  public record Accessor(Prop property, @Nullable String returnsField) {}

  private record Shape(
      String name,
      List<KtParameter> params,
      @Nullable KtTypeReference receiver,
      @Nullable KtTypeReference returns,
      Modifiers modifiers,
      @Nullable Accessor accessor) {}

  public final Owner owner;
  public final KtDeclaration psi;
  public final String name;
  public final List<KtParameter> params;
  public final @Nullable KtTypeReference receiver;
  public final @Nullable KtTypeReference returns;
  public final Modifiers modifiers;
  public final @Nullable Accessor accessor;
  public final List<PsiElement> roots = new ArrayList<>();
  private String id = "";

  private Fun(Owner owner, KtDeclaration psi, Shape shape) {
    this.owner = owner;
    this.psi = psi;
    this.name = shape.name();
    this.params = shape.params();
    this.receiver = shape.receiver();
    this.returns = shape.returns();
    this.modifiers = shape.modifiers();
    this.accessor = shape.accessor();
  }

  public static Fun named(Owner owner, KtNamedFunction psi) {
    Shape shape =
        new Shape(
            psi.getName(),
            psi.getValueParameters(),
            psi.getReceiverTypeReference(),
            psi.getTypeReference(),
            Modifiers.of(psi),
            null);
    Fun function = new Fun(owner, psi, shape);
    function.addRoot(psi.getBodyExpression());
    return function;
  }

  public static Fun primary(Owner owner, KtClassOrObject psi, List<PsiElement> roots) {
    KtPrimaryConstructor declared = psi.getPrimaryConstructor();
    Modifiers modifiers = declared == null ? Modifiers.NONE : Modifiers.of(declared);
    List<KtParameter> params = psi.getPrimaryConstructorParameters();
    Fun function = new Fun(owner, psi, new Shape(owner.name, params, null, null, modifiers, null));
    function.roots.addAll(roots);
    return function;
  }

  public static Fun secondary(Owner owner, KtSecondaryConstructor psi) {
    List<KtParameter> params = psi.getValueParameters();
    Shape shape = new Shape(owner.name, params, null, null, Modifiers.of(psi), null);
    Fun function = new Fun(owner, psi, shape);
    if (!psi.hasImplicitDelegationCall()) {
      function.roots.add(psi.getDelegationCall());
    }
    function.addRoot(psi.getBodyExpression());
    return function;
  }

  public static Fun ofAccessor(Accessor accessor, KtDeclaration psi, Modifiers modifiers) {
    Prop property = accessor.property();
    Shape shape = new Shape(property.name, List.of(), null, property.type, modifiers, accessor);
    return new Fun(property.owner, psi, shape);
  }

  private void addRoot(@Nullable PsiElement root) {
    if (root != null) {
      roots.add(root);
    }
  }

  public String id() {
    return id;
  }

  public void identify(String chosen) {
    this.id = chosen;
  }

  public boolean constructor() {
    return psi instanceof KtClassOrObject || psi instanceof KtSecondaryConstructor;
  }

  public int indexOf(@Nullable PsiElement parameter) {
    return parameter == null ? -1 : params.indexOf(parameter);
  }

  public String kind() {
    if (accessor != null) {
      return "accessor";
    }
    if (constructor()) {
      return "constructor";
    }
    return owner.module() ? "function" : "method";
  }
}
