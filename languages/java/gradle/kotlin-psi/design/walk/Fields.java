package nitpicker.kotlinpsi.design.walk;

import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.design.collect.Collaborators;
import nitpicker.kotlinpsi.design.collect.Reads;
import nitpicker.kotlinpsi.design.collect.Uses;
import nitpicker.kotlinpsi.design.lookup.Binding;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;

final class Fields {
  private final Ctx ctx;
  private final Fun function;
  private final Uses uses;
  private final Scope scope;
  private final Recorder recorder;
  private final Collaborators collaborators;
  private final Reads reads = new Reads();
  private final Set<String> own = new LinkedHashSet<>();
  private final Set<String> references = new LinkedHashSet<>();

  Fields(Scope scope, Uses uses, Recorder recorder) {
    this.ctx = scope.ctx;
    this.function = scope.function;
    this.uses = uses;
    this.scope = scope;
    this.recorder = recorder;
    this.collaborators = new Collaborators(ctx);
  }

  Set<String> own() {
    return own;
  }

  Set<String> references() {
    return references;
  }

  List<Object> reads() {
    return reads.facts();
  }

  void declared() {
    for (int i = 0; i < function.params.size(); i++) {
      KtParameter parameter = function.params.get(i);
      if (parameter.hasValOrVar()) {
        own.add(parameter.getName());
        hide(i);
      }
    }
    for (Prop prop : function.owner.props.values()) {
      if (prop.field && prop.source() != null) {
        own.add(prop.name);
      }
    }
  }

  private void hide(int parameter) {
    Uses.Use use = uses.of(parameter);
    if (use != null) {
      use.hide();
    }
  }

  void refer(Set<Fun> targets) {
    for (Fun target : targets) {
      if (target != function) {
        references.add(target.id());
      }
    }
  }

  void receiver(KtNameReferenceExpression reference) {
    if (ctx.bindings.bind(reference) instanceof Binding.Field field) {
      field(reference, field);
    }
  }

  void bare(KtNameReferenceExpression reference) {
    if (scope.escapes(reference) || !Scope.neutral(reference)) {
      hide(scope.parameterOf(reference));
    }
    receiver(reference);
  }

  private void field(KtNameReferenceExpression reference, Binding.Field field) {
    Prop prop = field.prop();
    if (!field.ofReceiver()) {
      refer(ctx.references.table(prop));
    }
    if (field.ofReceiver() && function.receiver != null) {
      Owner receiver = ctx.names.resolve(function.receiver, function.owner.source).owner;
      reads.record(function, receiver, access(prop, reference));
    } else if (prop.owner == function.owner) {
      own.add(prop.name);
    }
  }

  private Reads.Access access(Prop prop, KtExpression read) {
    KtExpression named =
        read instanceof KtQualifiedExpression qualified ? qualified.getSelectorExpression() : read;
    int line = function.owner.source.line(named);
    return new Reads.Access(prop.name, collaborators.decides(prop, read), line);
  }

  void ofStatic(KtQualifiedExpression read, Owner type, String name) {
    Owner holder = type.instance();
    Prop prop = holder == null ? null : ctx.members.prop(holder, name);
    if (prop == null) {
      return;
    }
    if (prop.getter() != null && holder != function.owner) {
      recorder.accessor(prop.getter(), null, read);
    }
    refer(ctx.references.table(prop));
  }

  void ofValue(KtQualifiedExpression read, String name) {
    KtExpression receiver = read.getReceiverExpression();
    Owner type = ctx.typer.typeOf(receiver).owner;
    Scope.Value value = scope.value(receiver);
    if (value != null) {
      use(value, read, known(type, name));
    }
    Prop prop = type == null ? null : ctx.members.prop(type, name);
    if (prop == null) {
      return;
    }
    if (value != null) {
      reads.record(value.id(), value.type().owner, access(prop, read));
    }
    if (scope.thisField(receiver) != null && prop.owner == function.owner) {
      own.add(prop.name);
    } else if (prop.getter() != null) {
      recorder.accessor(prop.getter(), receiver, read);
    }
  }

  void called(KtExpression receiver, KtCallExpression call, String name) {
    Scope.Value value = scope.value(receiver);
    if (value != null) {
      use(value, call, known(value.type().owner, name));
    }
  }

  private @Nullable String known(@Nullable Owner type, String member) {
    return type != null && ctx.members.hasMember(type, member) ? member : null;
  }

  private void use(Scope.Value value, KtExpression at, @Nullable String member) {
    Uses.Use use = uses.of(value.parameter());
    if (use == null) {
      return;
    }
    if (member == null || scope.escapes(at)) {
      use.hide();
    } else {
      use.field(member);
    }
  }
}
