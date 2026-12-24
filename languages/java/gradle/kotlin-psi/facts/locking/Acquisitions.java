package nitpicker.kotlinpsi.facts.locking;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import nitpicker.kotlinpsi.facts.names.LocalNames;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtValueArgument;

final class Acquisitions {
  private final FileContext context;
  private final LockHosts hosts;
  private final List<Object> found = new ArrayList<>();

  Acquisitions(FileContext context, LockHosts hosts) {
    this.context = context;
    this.hosts = hosts;
  }

  List<Object> found() {
    return found;
  }

  void call(KtCallExpression call, @Nullable Frame frame) {
    String host = hosts.kindOf(Invocations.calleeName(call));
    if (host == null || call.getLambdaArguments().isEmpty()) {
      return;
    }
    boolean block = LockHosts.SYNCHRONIZED.equals(host);
    PsiElement start = block ? call : Invocations.withReceiver(call);
    String lock = block ? firstArgument(call) : clip(Psi.receiverOf(call));
    if (lock != null) {
      found.add(
          m(
              "line",
              context.startLine(start),
              "host",
              host,
              "lock",
              lock,
              "synchronizedFunction",
              LockedFunctions.isSynchronized(call),
              "locals",
              LocalNames.of(Trees.bodyOwner(call)),
              "scopes",
              Frames.scopes(frame)));
    }
  }

  private static @Nullable String firstArgument(KtCallExpression call) {
    KtValueArgument first = call.getValueArguments().get(0);
    return first instanceof KtLambdaArgument ? null : clip(first.getArgumentExpression());
  }
}
