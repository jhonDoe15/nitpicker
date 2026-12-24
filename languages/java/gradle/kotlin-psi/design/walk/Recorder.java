package nitpicker.kotlinpsi.design.walk;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.design.collect.Branches;
import nitpicker.kotlinpsi.design.collect.Statements;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.design.resolve.CallResolver.Implicit;
import nitpicker.kotlinpsi.design.resolve.CallResolver.Resolved;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.design.value.Values;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;

final class Recorder {
  private static final String RECEIVER = "receiver";

  final Branches branches = new Branches();
  private final List<Map<String, Object>> calls = new ArrayList<>();
  private final Set<Object> hidden = new HashSet<>();
  private final Ctx ctx;
  private final Source source;
  private final Values values;
  private int finallyDepth;

  Recorder(Ctx ctx, Fun function) {
    this.ctx = ctx;
    this.source = function.owner.source;
    this.values = new Values(ctx, function);
  }

  List<Object> calls() {
    List<Object> visible = new ArrayList<>();
    for (Map<String, Object> call : calls) {
      if (!hidden.contains(call.get(RECEIVER))) {
        visible.add(call);
      }
    }
    return visible;
  }

  void inFinally(Runnable walk) {
    finallyDepth++;
    walk.run();
    finallyDepth--;
  }

  void outsideFinally(Runnable walk) {
    int before = finallyDepth;
    finallyDepth = 0;
    walk.run();
    finallyDepth = before;
  }

  void accessor(Fun getter, @Nullable KtExpression receiver, KtQualifiedExpression value) {
    calls.add(
        m(
            "target",
            getter.id(),
            "line",
            source.line(value.getSelectorExpression()),
            RECEIVER,
            values.key(receiver),
            "cleanup",
            cleanup(),
            "branch",
            branches.active(),
            "mutation",
            values.mutation(value)));
  }

  void call(KtCallExpression call, Resolved resolved, @Nullable KtExpression receiver) {
    Implicit implicit = resolved.implicit();
    if (implicit != null && implicit.opaque()) {
      hide(implicit.receiver());
    }
    Fun target = resolved.target();
    if (target == null) {
      return;
    }
    KtExpression whole = Ps.selectorCall(call);
    String key = keyOf(call, resolved, receiver);
    calls.add(
        m(
            "target",
            target.id(),
            "line",
            source.line(call.getCalleeExpression()),
            RECEIVER,
            key,
            "cleanup",
            cleanup(),
            "branch",
            branches.active(),
            "mutation",
            target.constructor() ? null : values.mutation(whole),
            "statement",
            key == null ? null : Statements.placeOf(whole)));
  }

  private void hide(KtExpression receiver) {
    String key = values.key(receiver);
    if (key != null) {
      hidden.add(key);
    }
  }

  private @Nullable String keyOf(
      KtCallExpression call, Resolved resolved, @Nullable KtExpression receiver) {
    if (Ps.receiverOf(call) != null) {
      return values.key(receiver);
    }
    if (resolved.implicit() != null) {
      return values.key(resolved.implicit().receiver());
    }
    return resolved.viaThis() ? "this" : null;
  }

  void closeAfterUse(KtExpression receiver, KtCallExpression call) {
    Owner type = ctx.typer.typeOf(receiver).owner;
    Fun close = type == null ? null : ctx.members.close(type);
    if (close != null) {
      calls.add(
          m(
              "target",
              close.id(),
              "line",
              source.line(call.getCalleeExpression()),
              RECEIVER,
              values.key(receiver),
              "cleanup",
              true));
    }
  }

  private @Nullable Object cleanup() {
    return finallyDepth > 0 ? Boolean.TRUE : null;
  }
}
