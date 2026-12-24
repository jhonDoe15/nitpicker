package nitpicker.kotlinpsi.bodies.scopes;

import static java.util.stream.Collectors.toSet;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;

import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtStringTemplateEntry;
import org.jetbrains.kotlin.psi.KtStringTemplateExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;

public final class ExceptionUses {
  private static final int PATH_LIMIT = 3;

  private final Places places;
  private final List<Object> uses = new ArrayList<>();

  public ExceptionUses(Places places) {
    this.places = places;
  }

  public List<Object> uses() {
    return uses;
  }

  public void collect(KtNamedFunction function, Frame frame) {
    Integer scope = places.scopeOf(frame);
    Set<String> parameters =
        function.getValueParameters().stream().map(KtParameter::getName).collect(toSet());
    Set<String> locals = new HashSet<>();
    Collection<KtNameReferenceExpression> references =
        PsiTreeUtil.collectElementsOfType(
            function.getBodyExpression(), KtNameReferenceExpression.class);
    for (KtNameReferenceExpression reference : references) {
      String name = reference.getReferencedName();
      boolean parameter = parameters.contains(name);
      if (isValue(reference) && (parameter || locals.contains(name))) {
        Map<String, Object> use = m("line", places.lineOf(reference), "scope", scope);
        use.putAll(describe(reference, parameter));
        uses.add(use);
        locals.add((String) use.get("local"));
      }
    }
  }

  private static boolean isValue(KtNameReferenceExpression reference) {
    return receiverOf(reference) == null && !(reference.getParent() instanceof KtCallExpression);
  }

  private static Map<String, Object> describe(
      KtNameReferenceExpression reference, boolean parameter) {
    List<Object> path = new ArrayList<>();
    KtExpression value = outermost(reference, path);
    PsiElement parent = value.getParent();
    return m(
        "name",
        reference.getReferencedName(),
        "parameter",
        parameter,
        "path",
        path,
        "context",
        contextOf(parent),
        "argumentOf",
        Shapes.calledName(Shapes.callTaking(parent)),
        "calls",
        enclosingCalls(value),
        "local",
        localHolding(value));
  }

  private static KtExpression outermost(KtExpression reference, List<Object> path) {
    KtExpression value = reference;
    while (path.size() < PATH_LIMIT
        && value.getParent() instanceof KtQualifiedExpression qualified) {
      path.add(Shapes.nameOrCallee(qualified.getSelectorExpression()));
      value = qualified;
    }
    return value;
  }

  private static @Nullable String contextOf(PsiElement parent) {
    if (parent instanceof KtStringTemplateEntry) {
      return "template";
    }
    if (Shapes.isOperation(parent, KtTokens.PLUS)) {
      return "concat";
    }
    return parent instanceof KtValueArgument ? "argument" : null;
  }

  private static List<Object> enclosingCalls(PsiElement start) {
    List<Object> calls = new ArrayList<>();
    PsiElement up = start.getParent();
    while (!(up instanceof KtNamedFunction)) {
      if (up instanceof KtCallExpression call) {
        calls.add(m("name", Shapes.calledName(call), "receiver", clip(receiverOf(call))));
      }
      up = up.getParent();
    }
    return calls;
  }

  private static @Nullable String localHolding(KtExpression value) {
    PsiElement parent = value.getParent();
    while (passesOn(parent)) {
      parent = parent.getParent();
    }
    return parent instanceof KtProperty property && property.isLocal() ? property.getName() : null;
  }

  private static boolean passesOn(PsiElement parent) {
    return parent instanceof KtStringTemplateEntry
        || parent instanceof KtStringTemplateExpression
        || parent instanceof KtParenthesizedExpression
        || Shapes.isOperation(parent, KtTokens.PLUS)
        || Shapes.isOperation(parent, KtTokens.ELVIS);
  }
}
