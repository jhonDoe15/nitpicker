package nitpicker.kotlinpsi.design.declare;

import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.syntax.Modifiers;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtThisExpression;

public final class Properties {
  private Properties() {}

  public static Prop declare(Owner owner, KtProperty declaration) {
    boolean isAbstract = abstractMember(owner, declaration);
    boolean field = !isAbstract && stored(declaration);
    Prop prop = new Prop(owner, declaration, field);
    KtPropertyAccessor getter = declaration.getGetter();
    if (getter != null && getter.hasBody()) {
      prop.expose(computedBy(prop, getter));
    } else if (isAbstract || exposesCollection(prop)) {
      Fun.Accessor accessor = new Fun.Accessor(prop, isAbstract ? null : prop.name);
      prop.expose(Fun.ofAccessor(accessor, declaration, prop.modifiers));
    }
    return prop;
  }

  public static void aliasAccessors(Owner owner) {
    for (Prop prop : owner.props.values()) {
      if (prop.getter() == null && prop.psi instanceof KtProperty declaration) {
        alias(prop, declaration, backing(owner, prop));
      }
    }
  }

  private static void alias(Prop prop, KtProperty declaration, @Nullable Prop backing) {
    if (backing != null) {
      Fun.Accessor accessor = new Fun.Accessor(prop, backing.name);
      prop.expose(Fun.ofAccessor(accessor, declaration, Modifiers.NONE));
    }
  }

  private static boolean stored(KtProperty declaration) {
    boolean valued = declaration.hasInitializer() || declaration.hasDelegate();
    return (valued || !computed(declaration)) && !declaration.hasModifier(KtTokens.CONST_KEYWORD);
  }

  private static boolean computed(KtProperty declaration) {
    return declaration.getAccessors().stream().anyMatch(KtPropertyAccessor::hasBody);
  }

  private static boolean abstractMember(Owner owner, KtProperty declaration) {
    boolean inInterface = owner.psi instanceof KtClass type && type.isInterface();
    return inInterface || declaration.hasModifier(KtTokens.ABSTRACT_KEYWORD);
  }

  private static Fun computedBy(Prop prop, KtPropertyAccessor getter) {
    Fun function = Fun.ofAccessor(new Fun.Accessor(prop, null), getter, prop.modifiers);
    function.roots.add(getter.getBodyExpression());
    return function;
  }

  private static boolean exposesCollection(Prop prop) {
    return isConstant(prop) && isOwnedCollection(prop) && !Mutables.readOnlyType(prop.type);
  }

  private static boolean isConstant(Prop prop) {
    return !(prop.modifiers.hidden() || prop.isVar);
  }

  private static boolean isOwnedCollection(Prop prop) {
    return prop.field && Mutables.created(prop);
  }

  private static @Nullable Prop backing(Owner owner, Prop prop) {
    if (!isConstant(prop)) {
      return null;
    }
    Prop backing = owner.props.get(fieldName(prop.init));
    boolean owned = backing != null && !backing.isVar && isOwnedCollection(backing);
    return owned ? backing : null;
  }

  private static @Nullable String fieldName(@Nullable KtExpression initializer) {
    KtExpression expression = Ps.strip(initializer);
    if (expression instanceof KtDotQualifiedExpression dot
        && dot.getReceiverExpression() instanceof KtThisExpression) {
      expression = dot.getSelectorExpression();
    }
    return expression instanceof KtNameReferenceExpression name ? name.getReferencedName() : null;
  }
}
