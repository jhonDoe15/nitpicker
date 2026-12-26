package nitpicker.kotlinpsi.coroutines;

import static nitpicker.kotlinpsi.syntax.Psi.childrenReversed;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.coroutines.CoroutineScopes.Scope;
import nitpicker.kotlinpsi.syntax.Lines;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.name.FqName;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClassInitializer;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtImportDirective;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtSecondaryConstructor;

public final class CoroutineFacts {
  private static final Set<String> TIMEOUTS = Set.of("withTimeout", "withTimeoutOrNull");
  private static final Set<String> FLOW_BUILDERS = Set.of("flow", "channelFlow", "callbackFlow");
  private static final String FLOW_PACKAGE = "kotlinx.coroutines.flow";

  private record Visit(PsiElement element, Scope scope) {}

  private final KtFile file;
  private final Set<String> timeoutNames = new HashSet<>(TIMEOUTS);
  private final Set<String> flowBuilders = new HashSet<>();
  private final Lines lines;
  private final List<Object> calls = new ArrayList<>();
  private final List<Object> timeouts = new ArrayList<>();

  public CoroutineFacts(KtFile file, String text) {
    this.file = file;
    this.lines = new Lines(text);
    for (KtImportDirective directive : file.getImportDirectives()) {
      addTimeoutName(directive);
      addFlowBuilders(directive);
    }
  }

  private void addTimeoutName(KtImportDirective directive) {
    FqName path = directive.getImportedFqName();
    String alias = directive.getAliasName();
    if (alias != null
        && path.asString().startsWith("kotlinx.coroutines.")
        && TIMEOUTS.contains(path.shortName().asString())) {
      timeoutNames.add(alias);
    }
  }

  private void addFlowBuilders(KtImportDirective directive) {
    String imported = directive.getImportedFqName().asString();
    String shortName = directive.getImportedFqName().shortName().asString();
    if (directive.isAllUnder() && FLOW_PACKAGE.equals(imported)) {
      flowBuilders.addAll(FLOW_BUILDERS);
    } else if (imported.equals(FLOW_PACKAGE + "." + shortName)
        && FLOW_BUILDERS.contains(shortName)) {
      String alias = directive.getAliasName();
      flowBuilders.add(alias == null ? shortName : alias);
    }
  }

  public @Nullable Map<String, Object> collect() {
    Deque<Visit> pending = new ArrayDeque<>(List.of(new Visit(file, Scope.none(null, null))));
    while (!pending.isEmpty()) {
      Visit visit = pending.pop();
      if (visit.element() instanceof KtCallExpression call) {
        observe(call, visit.scope());
      }
      Scope inner = scopeInside(visit.element(), visit.scope());
      childrenReversed(visit.element()).forEach(child -> pending.push(new Visit(child, inner)));
    }
    return calls.isEmpty() && timeouts.isEmpty() ? null : m("calls", calls, "timeouts", timeouts);
  }

  private Scope scopeInside(PsiElement element, Scope scope) {
    if (element instanceof KtNamedFunction function) {
      boolean suspend = function.hasModifier(KtTokens.SUSPEND_KEYWORD);
      return new Scope(suspend, false, scope.owner(), function.getName());
    }
    if (element instanceof KtClassOrObject klass) {
      return Scope.none(ownerOf(klass, scope.owner()), scope.function());
    }
    if (element instanceof KtPropertyAccessor
        || element instanceof KtClassInitializer
        || element instanceof KtSecondaryConstructor) {
      return scope.none();
    }
    return element instanceof KtLambdaExpression lambda
        ? CoroutineScopes.of(lambda, scope, flowBuilders)
        : scope;
  }

  private static String ownerOf(KtClassOrObject klass, @Nullable String enclosing) {
    String name = klass.getName();
    String simple = name == null ? "<anonymous>" : name;
    return enclosing == null ? simple : enclosing + "." + simple;
  }

  private void observe(KtCallExpression call, Scope scope) {
    String name = nameOf(call.getCalleeExpression());
    if (name == null) {
      return;
    }
    if (scope.coroutine() && !scope.offloaded()) {
      calls.add(record(call, name, scope));
    }
    if (timeoutNames.contains(name) && call.getLambdaArguments().size() == 1) {
      timeouts.add(timeout(call, name, scope));
    }
  }

  private Map<String, Object> record(KtCallExpression call, @Nullable String name, Scope scope) {
    KtExpression receiver = receiverOf(call);
    return m(
        "line",
        lines.index(call.getTextOffset()) + 1,
        "name",
        name,
        "owner",
        scope.owner(),
        "function",
        scope.function(),
        "qualifier",
        clip(receiver),
        "staticOwner",
        staticOwner(receiver),
        "receiverType",
        ReceiverTypes.of(receiver),
        "arguments",
        call.getValueArguments().size());
  }

  private static @Nullable String staticOwner(@Nullable KtExpression receiver) {
    Deque<String> names = new ArrayDeque<>();
    KtExpression current = receiver;
    while (current instanceof KtDotQualifiedExpression dotted
        && dotted.getSelectorExpression() instanceof KtNameReferenceExpression name) {
      names.push(name.getReferencedName());
      current = dotted.getReceiverExpression();
    }
    if (!(current instanceof KtNameReferenceExpression first)) {
      return null;
    }
    names.push(first.getReferencedName());
    return String.join(".", names);
  }

  private Map<String, Object> timeout(KtCallExpression call, String name, Scope scope) {
    KtLambdaExpression lambda = call.getLambdaArguments().get(0).getLambdaExpression();
    TimeoutBody body = new TimeoutBody(lambda.getBodyExpression());
    List<Object> inside = new ArrayList<>();
    for (KtCallExpression nested : body.calls()) {
      inside.add(record(nested, nameOf(nested.getCalleeExpression()), scope));
    }
    return m(
        "line",
        lines.index(call.getTextOffset()) + 1,
        "builder",
        name,
        "owner",
        scope.owner(),
        "function",
        scope.function(),
        "calls",
        inside,
        "references",
        body.references(),
        "whileLoops",
        body.whileLoops(),
        "opaqueLoops",
        body.opaqueLoops());
  }
}
