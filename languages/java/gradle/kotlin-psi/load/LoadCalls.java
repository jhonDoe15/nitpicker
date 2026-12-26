package nitpicker.kotlinpsi.load;

import static nitpicker.kotlinpsi.syntax.Psi.arguments;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import java.util.function.IntUnaryOperator;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;

public final class LoadCalls {
  private static final String NAME = "name";

  private final LoadTime time;
  private final IntUnaryOperator lineOf;
  private final List<Object> loads = new ArrayList<>();
  private final List<Object> bindings = new ArrayList<>();

  public LoadCalls(KtFile file, IntUnaryOperator lineOf) {
    this.time = new LoadTime(file);
    this.lineOf = lineOf;
  }

  public void observe(PsiElement element) {
    if (element instanceof KtCallExpression call) {
      call(call);
    } else if (element instanceof KtQualifiedExpression access) {
      access(access);
    } else if (element instanceof KtProperty property) {
      binding(property);
    }
  }

  public Map<String, Object> result() {
    return m("loads", loads, "bindings", bindings);
  }

  private void call(KtCallExpression call) {
    String name = nameOf(call.getCalleeExpression());
    Map<String, Object> context = name == null ? null : time.contextOf(call);
    if (context == null) {
      return;
    }
    KtExpression receiver = receiverOf(call);
    record(
        receiver == null ? call : call.getParent(),
        m(
            NAME,
            name,
            "call",
            true,
            "receiver",
            receiver == null ? List.of() : chain(receiver),
            "arguments",
            arguments(call)),
        context);
  }

  private void access(KtQualifiedExpression access) {
    if (!(access.getSelectorExpression() instanceof KtNameReferenceExpression name)) {
      return;
    }
    Map<String, Object> context = time.contextOf(access);
    if (context != null) {
      List<Object> receiver = chain(access.getReceiverExpression());
      record(access, m(NAME, nameOf(name), "call", false, "receiver", receiver), context);
    }
  }

  private void record(PsiElement top, Map<String, Object> item, Map<String, Object> context) {
    item.put("line", lineOf.applyAsInt(top.getTextRange().getStartOffset()));
    item.put("text", clip(top));
    item.put("context", context);
    loads.add(item);
  }

  private void binding(KtProperty property) {
    KtExpression initializer = property.getInitializer();
    if ((property.getTypeReference() == null && initializer == null)
        || (property.isLocal() && time.contextOf(property) == null)) {
      return;
    }
    bindings.add(
        m(
            NAME,
            property.getName(),
            "owner",
            LoadTime.qualified(property.getParent()),
            "local",
            property.isLocal(),
            "type",
            clip(property.getTypeReference()),
            "init",
            initializer == null ? null : chain(initializer)));
  }

  private static List<Object> chain(KtExpression expression) {
    Deque<Object> segments = new ArrayDeque<>();
    KtExpression current = KtPsiUtil.safeDeparenthesize(expression);
    while (current instanceof KtQualifiedExpression qualified) {
      segments.push(segment(qualified.getSelectorExpression()));
      current = KtPsiUtil.safeDeparenthesize(qualified.getReceiverExpression());
    }
    if (!(current instanceof KtThisExpression self && self.getLabelName() == null)) {
      segments.push(segment(current));
    }
    return new ArrayList<>(segments);
  }

  private static Map<String, Object> segment(@Nullable KtExpression expression) {
    if (expression instanceof KtNameReferenceExpression reference) {
      return m(NAME, nameOf(reference), "call", false);
    }
    if (expression instanceof KtCallExpression call && nameOf(call.getCalleeExpression()) != null) {
      return m(
          NAME, nameOf(call.getCalleeExpression()), "call", true, "arguments", arguments(call));
    }
    return m("opaque", true);
  }
}
