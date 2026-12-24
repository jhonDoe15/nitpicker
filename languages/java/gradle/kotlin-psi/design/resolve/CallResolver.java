package nitpicker.kotlinpsi.design.resolve;

import java.util.HashMap;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.design.lookup.Arity;
import nitpicker.kotlinpsi.design.lookup.Functions;
import nitpicker.kotlinpsi.design.lookup.Functions.Site;
import nitpicker.kotlinpsi.design.lookup.Overloads;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.design.model.Ty;
import nitpicker.kotlinpsi.design.resolve.Bindings.ExtensionLevel;
import nitpicker.kotlinpsi.design.resolve.Bindings.TypeLevel;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;

public final class CallResolver {
  public record Implicit(KtExpression receiver, boolean opaque) {}

  public record Resolved(
      @Nullable Fun target,
      @Nullable Owner constructed,
      boolean viaThis,
      @Nullable Implicit implicit) {
    private static final Resolved NONE = new Resolved(null, null, false, null);

    private static Resolved to(@Nullable Fun target) {
      return target == null ? NONE : new Resolved(target, null, false, null);
    }
  }

  private final Ctx ctx;
  private final Overloads overloads;
  private final Functions functions;
  private final Map<KtCallExpression, Resolved> memo = new HashMap<>();

  CallResolver(Ctx ctx) {
    this.ctx = ctx;
    this.overloads = new Overloads(ctx.names, ctx.hierarchy, ctx.typer::typeOf);
    this.functions = new Functions(ctx.index, ctx.names, ctx.hierarchy);
  }

  public @Nullable Fun target(KtCallExpression call) {
    return resolve(call).target();
  }

  public Resolved resolve(KtCallExpression call) {
    Resolved known = memo.get(call);
    if (known != null) {
      return known;
    }
    memo.put(call, Resolved.NONE);
    Resolved result = compute(call);
    memo.put(call, result);
    return result;
  }

  private Resolved compute(KtCallExpression call) {
    String name = Ps.name(call);
    if (name == null) {
      return Resolved.NONE;
    }
    Site site = new Site(name, Arity.args(call.getValueArguments()), ctx.sourceOf(call));
    KtExpression receiver = Ps.receiverOf(call);
    return receiver == null ? bare(call, site) : qualified(site, receiver);
  }

  private Resolved qualified(Site site, KtExpression receiver) {
    Owner staticOwner = ctx.bindings.staticOwner(receiver);
    if (staticOwner != null) {
      return staticCall(staticOwner, site);
    }
    Ty type = ctx.typer.typeOf(receiver);
    return type.owner == null ? extension(type, site) : memberCall(type, type.owner, site);
  }

  private Resolved staticCall(Owner staticOwner, Site site) {
    Owner holder = staticOwner.instance();
    List<Fun> members = holder == null ? List.of() : ctx.members.funs(holder, site.name());
    Fun found = overloads.pick(members, site.args());
    Owner nested = staticOwner.nested.get(site.name());
    return found == null && nested != null && members.isEmpty()
        ? constructor(nested, site.args())
        : Resolved.to(found);
  }

  private Resolved memberCall(Ty type, Owner owner, Site site) {
    List<Fun> members = ctx.members.funs(owner, site.name());
    boolean shadowed =
        ctx.members.prop(owner, site.name()) != null || Overloads.anyBindable(members, site.args());
    Fun member = overloads.pick(members, site.args());
    return shadowed ? Resolved.to(member) : extension(type, site);
  }

  private Resolved extension(Ty receiver, Site site) {
    return Resolved.to(functions.extension(receiver, site));
  }

  private Resolved bare(KtCallExpression call, Site site) {
    if (declaredLocally(call, site.name())) {
      return Resolved.NONE;
    }
    Resolved found = onImplicitReceiver(call, site);
    if (found != null) {
      return found;
    }
    Bindings.Enclosing enclosing = ctx.bindings.enclosing(call);
    for (Bindings.Level level : enclosing.levels()) {
      found =
          level instanceof TypeLevel type
              ? inType(type, site)
              : onReceiver((ExtensionLevel) level, site);
      if (found != null) {
        return level.blurred() ? Resolved.NONE : found;
      }
    }
    return enclosing.blurred() ? Resolved.NONE : topLevel(call, site);
  }

  private static boolean declaredLocally(KtCallExpression call, String name) {
    for (PsiElement p = call.getParent(); p != null; p = p.getParent()) {
      if (p instanceof KtBlockExpression block && Ps.declaresFunction(block, name)) {
        return true;
      }
    }
    return false;
  }

  private @Nullable Resolved onImplicitReceiver(KtCallExpression call, Site site) {
    KtExpression receiver = implicitReceiver(call);
    Owner owner = ctx.typer.typeOf(receiver).owner;
    if (receiver == null || owner == null) {
      return null;
    }
    Fun found = overloads.pick(ctx.members.funs(owner, site.name()), site.args());
    if (found != null) {
      return new Resolved(found, null, false, new Implicit(receiver, false));
    }
    return mayHave(owner, site.name())
        ? new Resolved(null, null, false, new Implicit(receiver, true))
        : null;
  }

  private @Nullable KtExpression implicitReceiver(KtCallExpression call) {
    for (PsiElement p = call.getParent(); p != null; p = p.getParent()) {
      if (p instanceof KtLambdaExpression lambda && ctx.lambdas.receiver(lambda)) {
        return Lambdas.implicitReceiver(lambda);
      }
    }
    return null;
  }

  private boolean mayHave(Owner owner, String name) {
    return ctx.members.hasMember(owner, name) || ctx.hierarchy.external(owner);
  }

  private @Nullable Resolved inType(TypeLevel level, Site site) {
    Owner owner = level.owner();
    if (level.holdsInstance()) {
      Fun found = overloads.pick(ctx.members.funs(owner, site.name()), site.args());
      if (found != null) {
        return new Resolved(found, null, level.innermost(), null);
      }
      if (mayHave(owner, site.name())) {
        return Resolved.NONE;
      }
    }
    Owner companion = owner.companion();
    Fun shared =
        companion == null
            ? null
            : overloads.pick(ctx.members.funs(companion, site.name()), site.args());
    return shared == null ? null : Resolved.to(shared);
  }

  private @Nullable Resolved onReceiver(ExtensionLevel level, Site site) {
    Owner receiver = ctx.names.resolve(level.receiver(), site.source()).owner;
    if (receiver == null) {
      return Resolved.NONE;
    }
    List<Fun> members = ctx.members.funs(receiver, site.name());
    Fun found = overloads.pick(members, site.args());
    if (found != null) {
      return new Resolved(found, null, true, null);
    }
    boolean unseen = !members.isEmpty() || ctx.hierarchy.external(receiver);
    return unseen ? Resolved.NONE : null;
  }

  List<Fun> plainTopLevel(String name, Source source) {
    return functions.plain(name, source);
  }

  private Resolved topLevel(KtCallExpression call, Site site) {
    List<Fun> plain = plainTopLevel(site.name(), site.source());
    Owner type = ctx.names.lookup(site.name(), call, site.source());
    if (type != null && type.constructible()) {
      return plain.isEmpty() ? constructor(type, site.args()) : Resolved.NONE;
    }
    return Resolved.to(overloads.pick(plain, site.args()));
  }

  public Resolved constructor(Owner type, List<Arity.Arg> args) {
    return new Resolved(overloads.pick(type.constructors, args), type, false, null);
  }
}
