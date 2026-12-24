package nitpicker.kotlinpsi.bodies;

import static nitpicker.kotlinpsi.syntax.Psi.arguments;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.bodies.calls.Arms;
import nitpicker.kotlinpsi.bodies.calls.Attempts;
import nitpicker.kotlinpsi.bodies.calls.Chain;
import nitpicker.kotlinpsi.bodies.scopes.Places;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtArrayAccessExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableReferenceExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtSafeQualifiedExpression;

final class Invocations {
  private static final String ARGUMENTS = "arguments";
  private static final String NAME = "name";
  private static final String RECEIVER = "receiver";

  private final Places places;
  private final Reads reads;
  private final Throwing throwing;
  private final List<Object> entries = new ArrayList<>();

  Invocations(Places places, Reads reads, Throwing throwing) {
    this.places = places;
    this.reads = reads;
    this.throwing = throwing;
  }

  List<Object> entries() {
    return entries;
  }

  void call(KtCallExpression call, @Nullable Frame frame) {
    String name = Shapes.calledName(call);
    if (name == null) {
      return;
    }
    Map<String, Object> data =
        m(
            NAME,
            name,
            ARGUMENTS,
            reads.arguments(call),
            "throwing",
            throwing.lambdaThrows(call) ? true : null,
            "guarded",
            Attempts.guarded(call) ? true : null);
    KtExpression receiver = receiverOf(call);
    KtExpression whole = call;
    if (receiver != null) {
      whole = (KtQualifiedExpression) call.getParent();
      data.put(RECEIVER, clip(receiver));
      data.put("receiverReads", reads.of(receiver));
      data.put("safe", whole instanceof KtSafeQualifiedExpression ? true : null);
      data.put("previous", previous(receiver));
    }
    data.putAll(Chain.of(whole, throwing::lambdaThrows));
    record(call, frame, data);
  }

  private static @Nullable Map<String, Object> previous(KtExpression receiver) {
    return Shapes.selected(receiver) instanceof KtCallExpression call
        ? m(NAME, Shapes.calledName(call), ARGUMENTS, arguments(call))
        : null;
  }

  void assignment(KtBinaryExpression expression, @Nullable Frame frame) {
    KtExpression right = expression.getRight();
    Map<String, Object> value = m("text", clip(right), "reads", reads.of(right));
    Map<String, Object> data = target(expression);
    if (data != null) {
      data.put("assign", true);
      data.put(ARGUMENTS, List.of(value));
      record(expression, frame, data);
    }
  }

  private static @Nullable Map<String, Object> target(KtBinaryExpression expression) {
    Object token = expression.getOperationToken();
    KtExpression left = expression.getLeft();
    if (token == KtTokens.PLUSEQ) {
      return m(NAME, "plusAssign", RECEIVER, clip(left));
    }
    if (token == KtTokens.MINUSEQ) {
      return m(NAME, "minusAssign", RECEIVER, clip(left));
    }
    return token == KtTokens.EQ ? assigned(left) : null;
  }

  private static @Nullable Map<String, Object> assigned(KtExpression left) {
    if (left instanceof KtArrayAccessExpression access) {
      return m(NAME, "set", RECEIVER, clip(access.getArrayExpression()));
    }
    if (left instanceof KtQualifiedExpression qualified) {
      return m(
          NAME,
          nameOf(qualified.getSelectorExpression()),
          RECEIVER,
          clip(qualified.getReceiverExpression()));
    }
    return left instanceof KtNameReferenceExpression ? m(NAME, nameOf(left)) : null;
  }

  void read(KtArrayAccessExpression access, @Nullable Frame frame) {
    if (access.getParent() instanceof KtBinaryExpression binary
        && binary.getLeft() == access
        && KtTokens.ALL_ASSIGNMENTS.contains(binary.getOperationToken())) {
      return;
    }
    List<Object> indexes = new ArrayList<>();
    for (KtExpression index : access.getIndexExpressions()) {
      indexes.add(m("text", clip(index)));
    }
    record(
        access,
        frame,
        m(
            NAME,
            "get",
            RECEIVER,
            clip(access.getArrayExpression()),
            "index",
            true,
            ARGUMENTS,
            indexes));
  }

  void reference(KtCallableReferenceExpression reference, @Nullable Frame frame) {
    record(
        reference,
        frame,
        m(
            NAME,
            reference.getCallableReference().getReferencedName(),
            "reference",
            true,
            RECEIVER,
            clip(reference.getReceiverExpression())));
  }

  private void record(PsiElement element, @Nullable Frame frame, Map<String, Object> data) {
    if (data.get(NAME) == null) {
      return;
    }
    Map<String, Object> entry = places.entry(element, frame);
    entry.putAll(data);
    entry.put("arms", Arms.of(element, places::lineAt));
    entries.add(entry);
  }
}
