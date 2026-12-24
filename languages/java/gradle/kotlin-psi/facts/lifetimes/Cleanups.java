package nitpicker.kotlinpsi.facts.lifetimes;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.facts.names.EnclosingName;
import nitpicker.kotlinpsi.facts.names.Symbols;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFinallySection;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtTryExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;
import org.jetbrains.kotlin.psi.psiUtil.KtPsiUtilKt;

public final class Cleanups {
  private static final String RECEIVER = "receiver";
  private static final String RECEIVER_TYPE = "receiverType";
  private static final Set<String> TIMEOUT = Set.of("withTimeout");
  private static final Set<String> INLINE =
      Set.of(
          "let",
          "run",
          "also",
          "apply",
          "with",
          "use",
          "runCatching",
          "repeat",
          "forEach",
          "forEachIndexed",
          "map",
          "mapNotNull",
          "filter",
          "takeIf",
          "takeUnless",
          "synchronized");

  private final FileContext context;
  private final Shields shields;
  private final Set<String> cancellations;
  private final Set<Integer> seen = new HashSet<>();
  private final List<Object> calls = new ArrayList<>();

  private record Section(String name, Map<String, Object> function) {}

  public Cleanups(FileContext context) {
    this.context = context;
    this.shields = new Shields(context.file());
    this.cancellations = Trees.withAliases(context.file(), Set.of("CancellationException"));
  }

  public Map<String, Object> result() {
    return m("cleanupCalls", calls.isEmpty() ? null : calls);
  }

  public void tryExpression(KtTryExpression expression, @Nullable Frame frame) {
    if (shields.surrounds(expression)) {
      return;
    }
    Map<String, Object> function = EnclosingName.partsOf(frame);
    KtFinallySection section = expression.getFinallyBlock();
    if (section != null) {
      visit(section.getFinalExpression(), new Section("finally", function));
    }
    if (hasTimeout(expression)) {
      return;
    }
    for (KtCatchClause clause : expression.getCatchClauses()) {
      if (catchesCancellation(clause)) {
        visit(clause.getCatchBody(), new Section("catch", function));
      }
    }
  }

  private static boolean hasTimeout(KtTryExpression expression) {
    return PsiTreeUtil.findChildrenOfType(expression.getTryBlock(), KtCallExpression.class).stream()
        .anyMatch(call -> Invocations.calls(call, TIMEOUT));
  }

  private boolean catchesCancellation(KtCatchClause clause) {
    String type = clause.getCatchParameter().getTypeReference().getText().replace("?", "").trim();
    return cancellations.contains(type.substring(type.lastIndexOf('.') + 1));
  }

  private void visit(PsiElement element, Section section) {
    if (element instanceof KtLambdaExpression || Trees.isBoundary(element)) {
      return;
    }
    if (element instanceof KtCallExpression call) {
      call(call, section);
      return;
    }
    for (PsiElement child : element.getChildren()) {
      visit(child, section);
    }
  }

  private void call(KtCallExpression call, Section section) {
    if (shields.isShield(call)) {
      return;
    }
    String name = Invocations.calleeName(call);
    if (name != null && seen.add(call.getTextOffset())) {
      calls.add(describe(call, name, section));
    }
    boolean inline = Invocations.calls(call, INLINE);
    for (KtValueArgument argument : call.getValueArguments()) {
      KtExpression value = Invocations.valueOf(argument);
      if (!(value instanceof KtLambdaExpression lambda)) {
        visit(value, section);
      } else if (inline) {
        visit(lambda.getBodyExpression(), section);
      }
    }
  }

  private Map<String, Object> describe(KtCallExpression call, String name, Section section) {
    Map<String, Object> fact =
        m("section", section.name(), "line", context.nameLine(call), "name", name);
    fact.putAll(section.function());
    if (Shields.WITH_CONTEXT.equals(name)) {
      fact.put("context", firstArgument(call));
    }
    KtExpression receiver = Psi.receiverOf(call);
    if (receiver == null) {
      fact.put("calleeType", Symbols.typeOf(call, name));
    } else {
      fact.put("qualifier", clip(receiver));
      fact.putAll(describe(receiver));
    }
    return fact;
  }

  private static Map<String, Object> describe(KtExpression receiver) {
    if (receiver instanceof KtThisExpression) {
      return m(RECEIVER, "this");
    }
    KtExpression subject = Trees.withoutThis(receiver);
    if (subject instanceof KtNameReferenceExpression reference) {
      return m(
          RECEIVER,
          "name",
          RECEIVER_TYPE,
          Symbols.typeOf(reference, reference.getReferencedName()));
    }
    KtCallExpression source = KtPsiUtilKt.getPossiblyQualifiedCallExpression(receiver);
    return source == null
        ? m(RECEIVER, "other")
        : m(RECEIVER, "call", RECEIVER_TYPE, Symbols.calleeType(source));
  }

  private static @Nullable String firstArgument(KtCallExpression call) {
    List<KtValueArgument> arguments = call.getValueArguments();
    return arguments.isEmpty() ? null : clip(arguments.get(0).getArgumentExpression());
  }
}
