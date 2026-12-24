package nitpicker.kotlinpsi.facts.updates;

import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFunction;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtTryExpression;
import org.jetbrains.kotlin.psi.KtWhenExpression;
import org.jetbrains.kotlin.psi.ValueArgument;

final class ValueScan {
  private static final String NAME = "name";
  private static final String RECEIVER_KIND = "kind";
  private static final Set<String> ASYNC = Set.of("async");

  private final List<Object> items = new ArrayList<>();
  private final List<String> reads = new ArrayList<>();
  private boolean calls;
  private boolean branching;

  static ValueScan of(@Nullable PsiElement value) {
    ValueScan scan = new ValueScan();
    if (value != null) {
      scan.walk(value);
    }
    return scan;
  }

  List<Object> items() {
    return items;
  }

  boolean hasCalls() {
    return calls;
  }

  boolean isBranching() {
    return branching;
  }

  boolean readsAnyOf(List<Object> names) {
    return reads.stream().anyMatch(names::contains);
  }

  private void walk(PsiElement element) {
    if (element instanceof KtLambdaExpression
        || element instanceof KtFunction
        || element instanceof KtClassOrObject) {
      return;
    }
    branching |= isBranch(element);
    if (element instanceof KtQualifiedExpression qualified) {
      qualified(qualified);
    } else if (element instanceof KtCallExpression call) {
      call(call, m(RECEIVER_KIND, "none"));
    } else if (element instanceof KtNameReferenceExpression name) {
      read(name, false);
    } else {
      for (PsiElement child : element.getChildren()) {
        walk(child);
      }
    }
  }

  private static boolean isBranch(PsiElement element) {
    return element instanceof KtIfExpression
        || element instanceof KtWhenExpression
        || element instanceof KtTryExpression
        || (element instanceof KtBinaryExpression binary && Trees.isShortCircuit(binary));
  }

  private void qualified(KtQualifiedExpression expression) {
    KtExpression receiver = expression.getReceiverExpression();
    walk(receiver);
    KtExpression selector = expression.getSelectorExpression();
    if (selector instanceof KtCallExpression call) {
      call(call, receiverOf(receiver));
    } else if (receiver instanceof KtThisExpression
        && selector instanceof KtNameReferenceExpression name) {
      read(name, true);
    }
  }

  private void read(KtNameReferenceExpression reference, boolean viaThis) {
    String name = reference.getReferencedName();
    reads.add(name);
    items.add(m("k", "read", NAME, name, "viaThis", viaThis));
  }

  private void call(KtCallExpression call, Map<String, Object> receiver) {
    for (ValueArgument argument : call.getValueArguments()) {
      walk(argument.getArgumentExpression());
    }
    String name = Invocations.calleeName(call);
    if (name != null) {
      calls = true;
      items.add(m("k", "call", NAME, name, "receiver", receiver));
    }
  }

  private static Map<String, Object> receiverOf(KtExpression receiver) {
    if (receiver instanceof KtThisExpression) {
      return m(RECEIVER_KIND, "this");
    }
    if (receiver instanceof KtNameReferenceExpression) {
      return m(RECEIVER_KIND, NAME, NAME, nameOf(receiver));
    }
    boolean async = receiver instanceof KtCallExpression call && Invocations.calls(call, ASYNC);
    return m(RECEIVER_KIND, async ? "async" : "other");
  }
}
