package nitpicker.kotlinpsi.facts.locking;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableReferenceExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtUnaryExpression;

public final class Locking {
  private final LockHosts hosts;
  private final Acquisitions acquisitions;
  private final FieldWrites writes;
  private final Set<String> privateFunctions = new HashSet<>();
  private final List<Object> lockedCalls = new ArrayList<>();
  private final List<Object> openCalls = new ArrayList<>();

  public Locking(FileContext context) {
    this.hosts = new LockHosts(context.file());
    this.acquisitions = new Acquisitions(context, hosts);
    this.writes = new FieldWrites(context);
    for (KtNamedFunction function :
        PsiTreeUtil.findChildrenOfType(context.file(), KtNamedFunction.class)) {
      if (function.hasModifier(KtTokens.PRIVATE_KEYWORD)) {
        privateFunctions.add(function.getName());
      }
    }
  }

  public void call(KtCallExpression call, @Nullable Frame frame) {
    String name = Invocations.calleeName(call);
    if (name != null && isOwnCall(call)) {
      if (LockedFunctions.isSynchronized(call) || hosts.isHeld(frame)) {
        lockedCalls.add(called(name, frame));
      } else if (privateFunctions.contains(name)) {
        openCalls.add(called(name, frame));
      }
    }
    acquisitions.call(call, frame);
  }

  public void reference(KtCallableReferenceExpression reference, @Nullable Frame frame) {
    String name = reference.getCallableReference().getReferencedName();
    if (privateFunctions.contains(name)) {
      openCalls.add(called(name, frame));
    }
  }

  public void assignment(KtBinaryExpression assignment, @Nullable Frame frame) {
    writes.assignment(assignment, frame);
  }

  public void step(KtUnaryExpression unary, @Nullable Frame frame) {
    writes.step(unary, frame);
  }

  public Map<String, Object> result() {
    return m(
        "lockAcquisitions",
        acquisitions.found(),
        "fieldWrites",
        writes.found(),
        "lockedCalls",
        lockedCalls,
        "lockHosts",
        hosts.kinds(),
        "openCalls",
        openCalls.isEmpty() ? null : openCalls);
  }

  private static Map<String, Object> called(String name, @Nullable Frame frame) {
    return m("name", name, "scopes", Frames.scopes(frame));
  }

  private static boolean isOwnCall(KtCallExpression call) {
    KtExpression receiver = Psi.receiverOf(call);
    return receiver == null || receiver instanceof KtThisExpression;
  }
}
