package nitpicker.kotlinpsi.bodies;

import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;

import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.bodies.calls.Attempts;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtImportDirective;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtThrowExpression;
import org.jetbrains.kotlin.psi.KtTypeReference;
import org.jetbrains.kotlin.psi.ValueArgument;

public final class Throwing {
  private static final Set<String> FAILING = Set.of("error", "TODO", "exitProcess");
  private static final Set<String> ASSERTION_FAILURES =
      Set.of("fail", "failBecauseExceptionWasNotThrown");
  private static final Set<String> ASSERTION_OWNERS =
      Set.of(
          "kotlin.test",
          "org.junit.jupiter.api",
          "org.junit.jupiter.api.Assertions",
          "org.junit.Assert",
          "org.assertj.core.api.Assertions",
          "org.assertj.core.api.Fail");

  private final Set<String> nothing;
  private final Map<String, String> imported = new HashMap<>();
  private final Set<String> wildcards = new HashSet<>();

  public Throwing(Set<String> nothing, KtFile file) {
    this.nothing = nothing;
    for (KtImportDirective directive : file.getImportDirectives()) {
      var path = directive.getImportPath();
      String full = path.getFqName().asString();
      if (path.isAllUnder()) {
        wildcards.add(full);
      } else {
        var alias = path.getAlias();
        imported.put(alias == null ? simpleName(full) : alias.asString(), full);
      }
    }
  }

  public static Set<String> nothingFunctions(List<KtFile> files) {
    Set<String> names = new HashSet<>();
    for (KtFile file : files) {
      for (KtNamedFunction function :
          PsiTreeUtil.collectElementsOfType(file, KtNamedFunction.class)) {
        names.addAll(nothingNames(function));
      }
    }
    return names;
  }

  private static Set<String> nothingNames(KtNamedFunction function) {
    KtTypeReference type = function.getTypeReference();
    String name = function.getName();
    return type != null && name != null && "Nothing".equals(type.getText().trim())
        ? Set.of(name)
        : Set.of();
  }

  public boolean fails(KtCallExpression call) {
    String name = Shapes.calledName(call);
    if (name == null) {
      return false;
    }
    KtExpression receiver = receiverOf(call);
    if (receiver != null) {
      return ASSERTION_FAILURES.contains(name) && isAssertionOwner(receiver.getText());
    }
    String full = imported.get(name);
    return full == null ? failsUnimported(name) : failsImported(full);
  }

  private static boolean isAssertionOwner(String owner) {
    return ASSERTION_OWNERS.stream()
        .anyMatch(full -> full.equals(owner) || full.endsWith("." + owner));
  }

  private boolean failsImported(String full) {
    String simple = simpleName(full);
    String owner = full.substring(0, Math.max(full.lastIndexOf('.'), 0));
    return (ASSERTION_FAILURES.contains(simple) && ASSERTION_OWNERS.contains(owner))
        || (FAILING.contains(simple) && owner.startsWith("kotlin"))
        || nothing.contains(simple);
  }

  private boolean failsUnimported(String name) {
    return FAILING.contains(name)
        || nothing.contains(name)
        || (ASSERTION_FAILURES.contains(name)
            && wildcards.stream().anyMatch(ASSERTION_OWNERS::contains));
  }

  private static String simpleName(String full) {
    return full.substring(full.lastIndexOf('.') + 1);
  }

  boolean throwsIn(PsiElement body) {
    return PsiTreeUtil.findChildOfType(body, KtThrowExpression.class) != null
        || PsiTreeUtil.collectElementsOfType(body, KtCallExpression.class).stream()
            .anyMatch(this::fails);
  }

  boolean lambdaThrows(KtCallExpression call) {
    for (ValueArgument argument : call.getValueArguments()) {
      if (argument.getArgumentExpression() instanceof KtLambdaExpression lambda
          && throwsIn(lambda.getBodyExpression())) {
        return true;
      }
    }
    return false;
  }

  static @Nullable Map<String, Object> thrown(KtThrowExpression expression) {
    return Shapes.selected(expression.getThrownExpression()) instanceof KtCallExpression created
        ? m("type", Shapes.calledName(created), "caught", Attempts.caught(expression) ? true : null)
        : null;
  }
}
