package nitpicker.kotlinpsi.facts.launches;

import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.textOf;

import java.util.ArrayList;
import java.util.LinkedHashSet;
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
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;

public final class UseLaunches {
  private static final Set<String> USE = Set.of("use");

  private final FileContext context;
  private final Set<String> launchNames;
  private final List<Object> launches = new ArrayList<>();

  private record Use(
      Set<String> names,
      @Nullable String implicit,
      String opened,
      KtLambdaExpression body,
      Map<String, Object> function) {}

  public UseLaunches(FileContext context) {
    this.context = context;
    this.launchNames = Trees.withAliases(context.file(), Set.of("launch", "async"));
  }

  public Map<String, Object> result() {
    return m("useLaunches", launches.isEmpty() ? null : launches);
  }

  public void call(KtCallExpression call, @Nullable Frame frame) {
    List<KtLambdaExpression> lambdas = Invocations.lambdasOf(call);
    if (lambdas.size() != 1 || !Invocations.calls(call, USE)) {
      return;
    }
    KtLambdaExpression body = lambdas.get(0);
    KtExpression receiver = Psi.receiverOf(call);
    Set<String> names = resourceNames(receiver, body.getValueParameters());
    if (!names.isEmpty()) {
      String opened = receiver == null ? "this" : textOf(receiver);
      Use use =
          new Use(names, ImplicitScope.around(call), opened, body, EnclosingName.partsOf(frame));
      scan(body.getBodyExpression(), use, false);
    }
  }

  private static Set<String> resourceNames(
      @Nullable KtExpression receiver, List<KtParameter> parameters) {
    Set<String> names = new LinkedHashSet<>();
    if (parameters.isEmpty()) {
      names.add("it");
    } else if (parameters.size() == 1 && parameters.get(0).getName() != null) {
      names.add(parameters.get(0).getName());
      names.remove("_");
    }
    if (receiver instanceof KtNameReferenceExpression reference) {
      names.add(reference.getReferencedName());
    }
    return names;
  }

  private void scan(PsiElement element, Use use, boolean inner) {
    if (element instanceof KtLambdaExpression || Trees.isBoundary(element)) {
      return;
    }
    if (element instanceof KtCallExpression call) {
      visit(call, use, inner);
    } else {
      for (PsiElement child : element.getChildren()) {
        scan(child, use, inner);
      }
    }
  }

  private void visit(KtCallExpression call, Use use, boolean inner) {
    List<KtLambdaExpression> lambdas = Invocations.lambdasOf(call);
    if (lambdas.isEmpty() || !Invocations.calls(call, launchNames)) {
      arguments(call, use, inner);
    } else if (!(inner && isImplicit(Psi.receiverOf(call)))) {
      launch(call, lambdas.get(lambdas.size() - 1), use);
    }
  }

  private void arguments(KtCallExpression call, Use use, boolean inner) {
    boolean nested = Invocations.calls(call, ImplicitScope.NESTED);
    boolean entered = nested || Invocations.calls(call, ImplicitScope.TRANSPARENT);
    for (KtValueArgument argument : call.getValueArguments()) {
      KtExpression value = Invocations.valueOf(argument);
      if (!(value instanceof KtLambdaExpression lambda)) {
        scan(value, use, inner);
      } else if (entered) {
        scan(lambda.getBodyExpression(), use, inner || nested);
      }
    }
  }

  private void launch(KtCallExpression call, KtLambdaExpression task, Use use) {
    String resource = ResourceUse.firstIn(task, use.names());
    Map<String, Object> scope = scopeOf(Psi.receiverOf(call), use);
    if (resource == null || scope.isEmpty() || !new Job(call, use.body()).outlives()) {
      return;
    }
    Map<String, Object> fact =
        m(
            "line",
            context.nameLine(call),
            "launch",
            Invocations.calleeName(call),
            "resource",
            resource,
            "opened",
            use.opened());
    fact.putAll(use.function());
    fact.putAll(scope);
    launches.add(fact);
  }

  private static boolean isImplicit(@Nullable KtExpression receiver) {
    return receiver == null || receiver instanceof KtThisExpression;
  }

  private static Map<String, Object> scopeOf(@Nullable KtExpression receiver, Use use) {
    if (receiver == null || receiver instanceof KtThisExpression) {
      return use.implicit() == null ? Map.of() : m("implicit", use.implicit());
    }
    if (!(Trees.withoutThis(receiver) instanceof KtNameReferenceExpression reference)) {
      return Map.of();
    }
    String name = reference.getReferencedName();
    PsiElement declared = Symbols.resolve(reference, name);
    if (declared != null && PsiTreeUtil.isAncestor(use.body(), declared, false)) {
      return Map.of();
    }
    return m("scope", name, "scopeType", Symbols.typeOf(reference, name));
  }
}
