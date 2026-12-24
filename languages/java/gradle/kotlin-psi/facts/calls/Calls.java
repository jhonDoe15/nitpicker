package nitpicker.kotlinpsi.facts.calls;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.List;
import java.util.stream.Stream;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableReferenceExpression;
import org.jetbrains.kotlin.psi.KtConstructorDelegationCall;

public final class Calls {
  private final Collected collected;
  private final Lookups lookups;
  private final Waits waits;

  public Calls(FileContext context, Collected collected) {
    this.collected = collected;
    this.lookups = new Lookups(context, collected);
    this.waits = new Waits(context, collected);
  }

  public void call(KtCallExpression call, @Nullable Frame frame) {
    String name = Invocations.calleeName(call);
    if (name != null) {
      add(name, clip(Psi.receiverOf(call)), Arguments.of(call.getValueArguments()));
      lookups.call(call, name, frame);
      waits.call(call, name, frame);
    }
  }

  public void reference(KtCallableReferenceExpression reference, @Nullable Frame frame) {
    collected.addReference(reference.getCallableReference().getReferencedName());
    lookups.reference(reference, frame);
  }

  public void constructor(KtConstructorDelegationCall call, @Nullable Frame frame) {
    Frame owner = Frames.nearest(frame, Frames.CLASS);
    if (owner == null || call.isImplicit()) {
      return;
    }
    Object name = call.isCallToThis() ? owner.data().get("name") : firstSuper(owner);
    if (name != null) {
      add(name, null, Arguments.of(call.getValueArguments()));
    }
  }

  private static @Nullable Object firstSuper(Frame owner) {
    return Stream.ofNullable(owner.data().get("supers"))
        .flatMap(supers -> ((List<?>) supers).stream())
        .findFirst()
        .orElse(null);
  }

  private void add(Object name, @Nullable String qualifier, Arguments arguments) {
    collected.addCall(
        m(
            "name",
            name,
            "qualifier",
            qualifier,
            "positional",
            arguments.positional(),
            "named",
            arguments.named(),
            "spread",
            arguments.spread(),
            "lambda",
            arguments.lambda()));
  }
}
