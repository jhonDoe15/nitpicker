package nitpicker.kotlinpsi.timeouts;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.chainRoot;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.descendants;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.enclosingBody;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.localValue;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.passesName;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.plain;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.simpleName;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.stops;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.variableName;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtThrowExpression;
import org.jetbrains.kotlin.psi.KtTryExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;

final class FutureWaits {
  private static final String TIMEOUT_EXCEPTION = "TimeoutException";
  private static final String NAME = "name";

  private FutureWaits() {}

  static @Nullable Map<String, Object> get(KtCallExpression call, KtExpression receiver) {
    KtTryExpression owner = timeoutTry(call);
    if (owner == null) {
      return null;
    }
    String variable = variableName(receiver);
    PsiElement body = enclosingBody(call);
    KtExpression origin = variable == null ? receiver : localValue(variable, call);
    return m(
        "kind",
        "get",
        "receiver",
        clip(receiver),
        "variable",
        variable,
        NAME,
        simpleName(receiver),
        "unit",
        unit(call.getValueArguments().get(1).getArgumentExpression()),
        "source",
        futureSource(receiver, call),
        "visible",
        origin != null,
        "executors",
        executors(origin, body, variable),
        "threads",
        threads(body, variable),
        "handlers",
        handlers(owner, variable),
        "stops",
        stops(body));
  }

  static Map<String, Object> futureTimeout(
      KtCallExpression call, KtExpression receiver, String name) {
    return m(
        "kind",
        name,
        "receiver",
        clip(receiver),
        NAME,
        simpleName(receiver),
        "source",
        futureSource(receiver, call));
  }

  private static List<Object> handlers(KtTryExpression owner, @Nullable String variable) {
    List<Object> handlers = new ArrayList<>();
    for (KtCatchClause clause : owner.getCatchClauses()) {
      if (catchesTimeout(clause)) {
        KtExpression handler = clause.getCatchBody();
        handlers.add(m("throws", throwsIn(handler), "passes", passes(handler, variable)));
      }
    }
    return handlers;
  }

  private static boolean catchesTimeout(KtCatchClause clause) {
    String type = clause.getCatchParameter().getTypeReference().getText();
    return TIMEOUT_EXCEPTION.equals(type) || type.endsWith("." + TIMEOUT_EXCEPTION);
  }

  private static @Nullable KtTryExpression timeoutTry(PsiElement start) {
    PsiElement child = start;
    PsiElement parent = start.getParent();
    while (!isBoundary(parent)) {
      if (parent instanceof KtTryExpression attempt
          && attempt.getTryBlock() == child
          && attempt.getCatchClauses().stream().anyMatch(FutureWaits::catchesTimeout)) {
        return attempt;
      }
      child = parent;
      parent = parent.getParent();
    }
    return null;
  }

  private static boolean isBoundary(PsiElement element) {
    return element instanceof KtNamedFunction
        || element instanceof KtFunctionLiteral
        || element instanceof KtClassOrObject
        || element instanceof KtFile;
  }

  private static boolean throwsIn(@Nullable PsiElement handler) {
    return descendants(handler, false).stream().anyMatch(KtThrowExpression.class::isInstance);
  }

  private static List<Object> passes(@Nullable PsiElement handler, @Nullable String variable) {
    List<Object> names = new ArrayList<>();
    for (PsiElement element : descendants(handler, true)) {
      if (element instanceof KtCallExpression call && passesName(call, variable)) {
        names.add(nameOf(call.getCalleeExpression()));
      }
    }
    return names;
  }

  private static @Nullable Map<String, Object> unit(@Nullable KtExpression argument) {
    KtExpression bare = plain(argument);
    if (bare instanceof KtDotQualifiedExpression qualified
        && qualified.getSelectorExpression() instanceof KtNameReferenceExpression name) {
      return m(
          "qualifier", clip(qualified.getReceiverExpression()), NAME, name.getReferencedName());
    }
    return bare instanceof KtNameReferenceExpression name
        ? m("qualifier", null, NAME, name.getReferencedName())
        : null;
  }

  private static List<Object> executors(
      @Nullable KtExpression origin, @Nullable PsiElement body, @Nullable String variable) {
    List<Object> names = new ArrayList<>();
    if (plain(origin) instanceof KtDotQualifiedExpression qualified
        && qualified.getSelectorExpression() instanceof KtCallExpression) {
      names.add(variableName(qualified.getReceiverExpression()));
    }
    for (PsiElement element : descendants(body, true)) {
      if (element instanceof KtDotQualifiedExpression qualified
          && qualified.getSelectorExpression() instanceof KtCallExpression selector
          && passesName(selector, variable)) {
        names.add(variableName(qualified.getReceiverExpression()));
      }
    }
    names.removeIf(Objects::isNull);
    return names;
  }

  private static List<Object> threads(@Nullable PsiElement body, @Nullable String variable) {
    List<Object> names = new ArrayList<>();
    for (PsiElement element : descendants(body, true)) {
      if (element instanceof KtProperty property
          && property.isLocal()
          && property.getInitializer() instanceof KtCallExpression created
          && "Thread".equals(nameOf(created.getCalleeExpression()))
          && passesName(created, variable)) {
        names.add(property.getName());
      }
    }
    return names;
  }

  private static @Nullable Map<String, Object> futureSource(KtExpression start, PsiElement at) {
    KtExpression root = chainRoot(start);
    if (root instanceof KtNameReferenceExpression reference) {
      KtExpression value = localValue(reference.getReferencedName(), at);
      root = value == null ? root : chainRoot(value);
    }
    if (root instanceof KtQualifiedExpression qualified
        && qualified.getSelectorExpression() instanceof KtCallExpression selector) {
      List<KtValueArgument> arguments = selector.getValueArguments();
      String executor =
          arguments.size() < 2 ? null : variableName(arguments.get(1).getArgumentExpression());
      return m(
          "receiver",
          clip(qualified.getReceiverExpression()),
          NAME,
          nameOf(selector.getCalleeExpression()),
          "executor",
          executor);
    }
    return null;
  }
}
