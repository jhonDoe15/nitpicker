package nitpicker.kotlinpsi.design.resolve;

import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.function.Supplier;
import nitpicker.kotlinpsi.design.lookup.Binding;
import nitpicker.kotlinpsi.design.lookup.Elements;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.model.Ty;
import nitpicker.kotlinpsi.design.resolve.Bindings.ExtensionLevel;
import nitpicker.kotlinpsi.design.resolve.Bindings.Level;
import nitpicker.kotlinpsi.design.resolve.Bindings.TypeLevel;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpressionWithTypeRHS;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableDeclaration;
import org.jetbrains.kotlin.psi.KtConstantExpression;
import org.jetbrains.kotlin.psi.KtDestructuringDeclarationEntry;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtPostfixExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtStringTemplateExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtTypeReference;

public final class Typer {
  private static final Set<String> RECEIVER_RETURNING =
      Set.of("also", "apply", "takeIf", "takeUnless", "onEach");

  private final Ctx ctx;
  private final Map<PsiElement, Ty> memo = new HashMap<>();
  private final Set<PsiElement> active = new HashSet<>();

  Typer(Ctx ctx) {
    this.ctx = ctx;
  }

  public Ty typeOf(@Nullable KtExpression expression) {
    KtExpression e = Ps.parens(expression);
    return e == null ? Ty.UNKNOWN : remember(e, () -> compute(e));
  }

  private Ty remember(PsiElement key, Supplier<Ty> type) {
    Ty known = memo.get(key);
    if (known != null) {
      return known;
    }
    if (!active.add(key)) {
      return Ty.UNKNOWN;
    }
    try {
      Ty computed = type.get();
      memo.put(key, computed);
      return computed;
    } finally {
      active.remove(key);
    }
  }

  private Ty compute(KtExpression e) {
    if (e instanceof KtConstantExpression constant) {
      return Ty.ofConstant(constant);
    }
    if (e instanceof KtStringTemplateExpression) {
      return Ty.text("String");
    }
    if (e instanceof KtPostfixExpression postfix) {
      boolean asserted = postfix.getOperationToken() == KtTokens.EXCLEXCL;
      return asserted ? typeOf(postfix.getBaseExpression()) : Ty.UNKNOWN;
    }
    if (e instanceof KtBinaryExpressionWithTypeRHS cast) {
      return ctx.names.resolve(cast.getRight(), ctx.sourceOf(e));
    }
    return e instanceof KtBinaryExpression binary ? elvisType(binary) : named(e);
  }

  private Ty elvisType(KtBinaryExpression binary) {
    if (binary.getOperationToken() != KtTokens.ELVIS) {
      return Ty.UNKNOWN;
    }
    Ty left = typeOf(binary.getLeft());
    return left.known() ? left : typeOf(binary.getRight());
  }

  private Ty named(KtExpression e) {
    if (e instanceof KtThisExpression self) {
      return thisType(self);
    }
    if (e instanceof KtNameReferenceExpression name) {
      return nameType(name);
    }
    if (e instanceof KtQualifiedExpression qualified) {
      return qualifiedType(qualified);
    }
    return e instanceof KtCallExpression call ? callType(call) : Ty.UNKNOWN;
  }

  private Ty thisType(KtThisExpression e) {
    String label = e.getLabelName();
    for (Level level : ctx.bindings.enclosing(e).levels()) {
      if (level.blurred()) {
        return Ty.UNKNOWN;
      }
      if (label == null || label.equals(labelOf(level))) {
        return typeAt(level);
      }
    }
    return Ty.UNKNOWN;
  }

  private static String labelOf(Level level) {
    return level instanceof TypeLevel type
        ? type.owner().name
        : ((ExtensionLevel) level).function().getName();
  }

  private Ty typeAt(Level level) {
    if (level instanceof TypeLevel type) {
      return Ty.of(type.owner());
    }
    ExtensionLevel extension = (ExtensionLevel) level;
    return ctx.names.resolve(extension.receiver(), ctx.sourceOf(extension.function()));
  }

  private Ty nameType(KtNameReferenceExpression ref) {
    Binding binding = ctx.bindings.bind(ref);
    if (binding instanceof Binding.Local local) {
      return localType(local.declaration());
    }
    if (binding instanceof Binding.Field field) {
      return propType(field.prop());
    }
    return binding instanceof Binding.Type type ? Ty.of(type.owner().instance()) : Ty.UNKNOWN;
  }

  public Ty localType(PsiElement declaration) {
    return remember(declaration, () -> declaredType(declaration));
  }

  private Ty declaredType(PsiElement declaration) {
    if (declaration instanceof KtFunctionLiteral) {
      return lambdaValue(declaration);
    }
    if (declaration instanceof KtDestructuringDeclarationEntry) {
      return Ty.UNKNOWN;
    }
    KtTypeReference declared = ((KtCallableDeclaration) declaration).getTypeReference();
    if (declared != null) {
      return ctx.names.resolve(declared, ctx.sourceOf(declaration));
    }
    return declaration instanceof KtProperty property
        ? typeOf(property.getInitializer())
        : lambdaValue(declaration.getParent().getParent());
  }

  private Ty lambdaValue(PsiElement literal) {
    KtExpression receiver = ctx.lambdas.valueReceiver(literal);
    return receiver == null ? elementType(ctx.lambdas.elementsOf(literal)) : typeOf(receiver);
  }

  private Ty elementType(@Nullable KtExpression collection) {
    if (!(Ps.strip(collection) instanceof KtNameReferenceExpression name)) {
      return Ty.UNKNOWN;
    }
    Binding binding = ctx.bindings.bind(name);
    Prop field = binding.field();
    PsiElement declaration = field == null ? binding.local() : field.psi;
    return ctx.names.resolve(Elements.typeIn(declaration), ctx.sourceOf(name));
  }

  public Ty propType(Prop prop) {
    return remember(
        prop.psi,
        () ->
            prop.type == null
                ? typeOf(prop.init)
                : ctx.names.resolve(prop.type, prop.owner.source));
  }

  private Ty returnType(Fun function) {
    if (function.returns != null) {
      return ctx.names.resolve(function.returns, function.owner.source);
    }
    KtNamedFunction declaration = (KtNamedFunction) function.psi;
    return declaration.hasBlockBody() ? Ty.UNKNOWN : typeOf(declaration.getBodyExpression());
  }

  private Ty qualifiedType(KtQualifiedExpression q) {
    KtExpression selector = q.getSelectorExpression();
    if (selector instanceof KtCallExpression call) {
      return callType(call);
    }
    if (!(selector instanceof KtNameReferenceExpression ref)) {
      return Ty.UNKNOWN;
    }
    String name = ref.getReferencedName();
    Owner staticOwner = ctx.bindings.staticOwner(q.getReceiverExpression());
    return staticOwner == null
        ? memberType(typeOf(q.getReceiverExpression()).owner, name)
        : staticMember(staticOwner, name);
  }

  private Ty staticMember(Owner owner, String name) {
    Owner nested = owner.nested.get(name);
    if (nested != null) {
      return Ty.of(nested.instance());
    }
    return owner.cases.contains(name) ? Ty.of(owner) : memberType(owner.instance(), name);
  }

  private Ty memberType(@Nullable Owner owner, String name) {
    Prop prop = owner == null ? null : ctx.members.prop(owner, name);
    return prop == null ? Ty.UNKNOWN : propType(prop);
  }

  private Ty callType(KtCallExpression call) {
    CallResolver.Resolved resolved = ctx.calls.resolve(call);
    if (resolved.constructed() != null) {
      return Ty.of(resolved.constructed());
    }
    if (resolved.target() != null) {
      return returnType(resolved.target());
    }
    boolean same = RECEIVER_RETURNING.contains(String.valueOf(Ps.name(call)));
    return same ? typeOf(Ps.receiverOf(call)) : Ty.UNKNOWN;
  }
}
