package nitpicker.kotlinpsi.design.resolve;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.design.lookup.Binding;
import nitpicker.kotlinpsi.design.lookup.Declared;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtSimpleNameExpression;
import org.jetbrains.kotlin.psi.KtTypeReference;

public final class Bindings {
  private static final Set<String> ENUM_MEMBERS = Set.of("name", "ordinal");

  private final Ctx ctx;

  Bindings(Ctx ctx) {
    this.ctx = ctx;
  }

  sealed interface Level {
    boolean blurred();
  }

  record ExtensionLevel(KtNamedFunction function, KtTypeReference receiver, boolean blurred)
      implements Level {}

  record TypeLevel(Owner owner, boolean instance, boolean innermost, boolean blurred)
      implements Level {
    boolean holdsInstance() {
      return instance || owner.object();
    }
  }

  record Enclosing(List<Level> levels, boolean blurred) {}

  private final class Climb {
    private boolean blurred;
    private boolean instance = true;
    private boolean innermost = true;

    @Nullable
    Level at(PsiElement p) {
      if (p instanceof KtNamedFunction function) {
        KtTypeReference receiver = function.getReceiverTypeReference();
        return receiver == null ? null : new ExtensionLevel(function, receiver, blurred);
      }
      if (p instanceof KtLambdaExpression lambda) {
        blurred |= ctx.lambdas.receiver(lambda);
        return null;
      }
      return p instanceof KtClassOrObject type ? atType(type) : null;
    }

    private @Nullable Level atType(KtClassOrObject type) {
      Owner owner = ctx.index.byPsi.get(type);
      if (owner == null) {
        blurred = true;
        return null;
      }
      Level level = new TypeLevel(owner, instance, innermost, blurred);
      instance &= type instanceof KtClass inner && inner.isInner();
      innermost = false;
      return level;
    }
  }

  public Binding bind(KtSimpleNameExpression ref) {
    String name = ref.getReferencedName();
    Declared declared = new Declared(name, ref);
    Climb climb = new Climb();
    for (PsiElement p = ref.getParent(); p != null; p = p.getParent()) {
      PsiElement local = declared.in(p);
      if (local != null) {
        return new Binding.Local(local);
      }
      if (p instanceof KtPropertyAccessor accessor && "field".equals(name)) {
        return accessorField(accessor, climb.blurred);
      }
      Binding found = member(climb.at(p), name);
      if (found != null) {
        return found;
      }
    }
    return climb.blurred ? Binding.Unknown.INSTANCE : topLevel(name, ref);
  }

  Enclosing enclosing(PsiElement at) {
    List<Level> levels = new ArrayList<>();
    Climb climb = new Climb();
    for (PsiElement p = at.getParent(); p != null; p = p.getParent()) {
      Level level = climb.at(p);
      if (level != null) {
        levels.add(level);
      }
    }
    return new Enclosing(levels, climb.blurred);
  }

  private Binding accessorField(KtPropertyAccessor accessor, boolean blurred) {
    KtProperty property = accessor.getProperty();
    Owner owner = ctx.index.byPsi.get(PsiTreeUtil.getParentOfType(property, KtClassOrObject.class));
    Prop prop = owner == null ? null : owner.props.get(property.getName());
    return prop == null || blurred ? Binding.Unknown.INSTANCE : new Binding.Field(prop, false);
  }

  private @Nullable Binding member(@Nullable Level level, String name) {
    if (level == null) {
      return null;
    }
    Binding found =
        level instanceof TypeLevel type
            ? ofType(type, name)
            : ofReceiver((ExtensionLevel) level, name);
    return found != null && level.blurred() ? Binding.Unknown.INSTANCE : found;
  }

  private @Nullable Binding ofReceiver(ExtensionLevel level, String name) {
    Owner receiver = ctx.names.resolve(level.receiver(), ctx.sourceOf(level.function())).owner;
    if (receiver == null) {
      return Binding.Unknown.INSTANCE;
    }
    Prop prop = ctx.members.prop(receiver, name);
    if (prop != null) {
      return new Binding.Field(prop, true);
    }
    return ctx.hierarchy.external(receiver) ? Binding.Unknown.INSTANCE : null;
  }

  private @Nullable Binding ofType(TypeLevel level, String name) {
    Owner owner = level.owner();
    Prop prop = level.holdsInstance() ? ctx.members.prop(owner, name) : null;
    if (prop != null) {
      return new Binding.Field(prop, false);
    }
    Owner companion = owner.companion();
    Prop shared = companion == null ? null : ctx.members.prop(companion, name);
    if (shared != null) {
      return new Binding.Field(shared, false);
    }
    return level.instance() && inheritsUnseen(owner, name) ? Binding.Unknown.INSTANCE : null;
  }

  private boolean inheritsUnseen(Owner owner, String name) {
    boolean isEnum = owner.psi instanceof KtClass type && type.isEnum();
    return ctx.hierarchy.external(owner) || (isEnum && ENUM_MEMBERS.contains(name));
  }

  private Binding topLevel(String name, KtSimpleNameExpression at) {
    Source source = ctx.sourceOf(at);
    String imported = source.imports.get(name);
    Binding found =
        imported != null ? importedProp(imported, source) : unimportedProp(name, source);
    if (found != null) {
      return found;
    }
    Owner type = ctx.names.lookup(name, at, source);
    return type == null ? Binding.Unknown.INSTANCE : new Binding.Type(type);
  }

  private @Nullable Binding importedProp(String imported, Source source) {
    int dot = imported.lastIndexOf('.');
    String pkg = dot < 0 ? "" : imported.substring(0, dot);
    return single(ctx.index.topProps(pkg, imported.substring(dot + 1)), source);
  }

  private @Nullable Binding unimportedProp(String name, Source source) {
    Binding same = single(ctx.index.topProps(source.pkg, name), source);
    if (same != null) {
      return same;
    }
    List<Binding> found = new ArrayList<>();
    for (String prefix : source.stars) {
      Binding candidate = single(ctx.index.topProps(prefix, name), source);
      if (candidate != null) {
        found.add(candidate);
      }
    }
    return only(found);
  }

  private static @Nullable Binding single(List<Prop> props, Source source) {
    List<Binding> visible = new ArrayList<>();
    for (Prop prop : props) {
      if (!prop.modifiers.isPrivate() || prop.owner.source == source) {
        visible.add(new Binding.Field(prop, false));
      }
    }
    return only(visible);
  }

  private static @Nullable Binding only(List<Binding> found) {
    if (found.isEmpty()) {
      return null;
    }
    return found.size() == 1 ? found.get(0) : Binding.Unknown.INSTANCE;
  }

  public @Nullable Owner staticOwner(KtExpression expression) {
    KtExpression root = expression;
    Deque<String> parts = new ArrayDeque<>();
    while (Ps.parens(root) instanceof KtDotQualifiedExpression dot
        && dot.getSelectorExpression() instanceof KtNameReferenceExpression selector) {
      parts.push(selector.getReferencedName());
      root = dot.getReceiverExpression();
    }
    return Ps.parens(root) instanceof KtNameReferenceExpression name
        ? typeAt(name, parts, expression)
        : null;
  }

  private @Nullable Owner typeAt(
      KtNameReferenceExpression root, Deque<String> rest, KtExpression expression) {
    Binding first = bind(root);
    if (rest.isEmpty()) {
      return first instanceof Binding.Type type ? type.owner() : null;
    }
    if (first instanceof Binding.Local || first instanceof Binding.Field) {
      return null;
    }
    rest.push(root.getReferencedName());
    return ctx.names.chain(List.copyOf(rest), expression, ctx.sourceOf(expression));
  }
}
