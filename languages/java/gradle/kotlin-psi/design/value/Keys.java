package nitpicker.kotlinpsi.design.value;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.design.lookup.Binding;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Ty;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtDestructuringDeclarationEntry;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedDeclaration;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtThisExpression;

final class Keys {
  private static final int MAX_ALIASES = 4;

  private final Ctx ctx;
  private final Fun function;
  private final Locals locals;
  private final Map<String, Set<PsiElement>> declarations = new HashMap<>();
  private final List<PsiElement> literals = new ArrayList<>();

  Keys(Ctx ctx, Fun function, Locals locals) {
    this.ctx = ctx;
    this.function = function;
    this.locals = locals;
    for (KtParameter parameter : function.params) {
      declare(parameter);
    }
    for (PsiElement root : function.roots) {
      PsiTreeUtil.findChildrenOfType(root, KtNamedDeclaration.class).stream()
          .filter(Keys::local)
          .forEach(this::declare);
      literals.addAll(PsiTreeUtil.findChildrenOfType(root, KtFunctionLiteral.class));
    }
  }

  private static boolean local(KtNamedDeclaration declaration) {
    return declaration instanceof KtProperty property
        ? property.isLocal()
        : declaration instanceof KtParameter
            || declaration instanceof KtDestructuringDeclarationEntry;
  }

  private void declare(KtNamedDeclaration declaration) {
    declarations
        .computeIfAbsent(declaration.getName(), key -> new LinkedHashSet<>())
        .add(declaration);
  }

  @Nullable
  String of(@Nullable KtExpression expression) {
    String alias = null;
    KtExpression current = Ps.strip(expression);
    for (int hops = 0; current instanceof KtNameReferenceExpression name; hops++) {
      KtExpression origin = originOf(name, hops);
      if (origin == null) {
        break;
      }
      alias = aliasName(name, alias);
      current = Ps.strip(origin);
    }
    String key = keyOf(current);
    return key == null ? alias : key;
  }

  private @Nullable KtExpression originOf(KtNameReferenceExpression name, int hops) {
    PsiElement declaration = ctx.bindings.bind(name).local();
    if (declaration instanceof KtProperty property) {
      return hops < MAX_ALIASES && !locals.reassigned(property) ? aliasOf(property) : null;
    }
    return declaration == null ? null : lambdaReceiver(declaration);
  }

  private static @Nullable KtExpression aliasOf(KtProperty property) {
    KtExpression value = Ps.strip(property.getInitializer());
    return value instanceof KtNameReferenceExpression || value instanceof KtDotQualifiedExpression
        ? value
        : null;
  }

  private @Nullable KtExpression lambdaReceiver(PsiElement declaration) {
    PsiElement literal =
        declaration instanceof KtParameter ? declaration.getParent().getParent() : declaration;
    return ctx.lambdas.valueReceiver(literal);
  }

  private @Nullable String aliasName(
      KtNameReferenceExpression reference, @Nullable String otherwise) {
    PsiElement declaration = ctx.bindings.bind(reference).local();
    return declaration instanceof KtProperty
        ? unique(reference.getReferencedName(), declaration)
        : otherwise;
  }

  private @Nullable String keyOf(@Nullable KtExpression e) {
    if (e instanceof KtThisExpression self) {
      return isThis(self) ? "this" : null;
    }
    if (e instanceof KtNameReferenceExpression name) {
      return nameKey(name);
    }
    return e instanceof KtDotQualifiedExpression dot
            && Ps.strip(dot.getReceiverExpression()) instanceof KtThisExpression self
            && isThis(self)
            && dot.getSelectorExpression() instanceof KtNameReferenceExpression selector
        ? fieldKey(ctx.bindings.bind(selector))
        : null;
  }

  private boolean isThis(KtThisExpression e) {
    Ty type = ctx.typer.typeOf(e);
    return type.owner == function.owner || (function.receiver != null && type.known());
  }

  private @Nullable String nameKey(KtNameReferenceExpression reference) {
    Binding binding = ctx.bindings.bind(reference);
    PsiElement declaration = binding.local();
    if (declaration == null) {
      return fieldKey(binding);
    }
    String name = reference.getReferencedName();
    if (declaration instanceof KtFunctionLiteral) {
      return name + "@" + (literals.indexOf(declaration) + 1);
    }
    boolean replaced = declaration instanceof KtProperty property && locals.reassigned(property);
    return replaced ? null : unique(name, declaration);
  }

  private @Nullable String fieldKey(Binding binding) {
    if (!(binding instanceof Binding.Field field) || field.ofReceiver()) {
      return null;
    }
    Owner owner = field.prop().owner;
    if (owner.module()) {
      return field.prop().name;
    }
    return owner == function.owner ? "this." + field.prop().name : null;
  }

  private String unique(String name, PsiElement declaration) {
    Set<PsiElement> all = declarations.getOrDefault(name, Set.of());
    return all.size() <= 1 ? name : name + "@" + (new ArrayList<>(all).indexOf(declaration) + 1);
  }
}
