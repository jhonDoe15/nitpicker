package nitpicker.kotlinpsi.facts.predicates;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.facts.updates.SizedWrites;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDestructuringDeclaration;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtThrowExpression;

public final class SizeGuards {
  private static final Set<String> REQUIRING = Set.of("require", "check");

  private SizeGuards() {}

  public static @Nullable List<String> checkedAt(PsiElement site) {
    Set<String> checked = new LinkedHashSet<>();
    Set<String> shadowed = new HashSet<>(List.of("it"));
    for (PsiElement at = site; at != null && !(at instanceof KtNamedFunction); at = at.getParent()) {
      shadowed.addAll(declaredBy(at));
      if (at.getParent() instanceof KtBlockExpression block) {
        for (String name : guardedBefore(block, at)) {
          if (!shadowed.contains(name)) {
            checked.add(name);
          }
        }
      }
    }
    return checked.isEmpty() ? null : new ArrayList<>(checked);
  }

  private static Set<String> declaredBy(PsiElement element) {
    Set<String> names = new HashSet<>();
    if (element instanceof KtFunctionLiteral literal) {
      for (KtParameter parameter : literal.getValueParameters()) {
        KtDestructuringDeclaration parts = parameter.getDestructuringDeclaration();
        if (parts == null) {
          names.add(parameter.getName());
        } else {
          parts.getEntries().forEach(entry -> names.add(entry.getName()));
        }
      }
    } else if (element instanceof KtForExpression each && each.getLoopParameter() != null) {
      names.add(each.getLoopParameter().getName());
    }
    return names;
  }

  private static List<String> guardedBefore(KtBlockExpression block, PsiElement site) {
    List<KtExpression> statements = block.getStatements();
    int end = statements.indexOf(site);
    List<String> names = new ArrayList<>();
    for (int index = 0; index < end; index++) {
      KtExpression statement = statements.get(index);
      for (String name : guarded(statement)) {
        if (!SizedWrites.after(statement, name)) {
          names.add(name);
        }
      }
    }
    return names;
  }

  private static List<String> guarded(KtExpression statement) {
    List<String> names = new ArrayList<>();
    if (statement instanceof KtIfExpression branch && leaves(branch.getThen())) {
      for (KtExpression condition : joined(branch.getCondition(), KtTokens.OROR)) {
        add(names, SizeLimits.rejected(condition));
      }
    } else if (statement instanceof KtCallExpression call
        && REQUIRING.contains(calledName(call))
        && !call.getValueArguments().isEmpty()) {
      KtExpression required = call.getValueArguments().get(0).getArgumentExpression();
      for (KtExpression condition : joined(required, KtTokens.ANDAND)) {
        add(names, SizeLimits.required(condition));
      }
    }
    return names;
  }

  private static void add(List<String> names, @Nullable String name) {
    if (name != null) {
      names.add(name);
    }
  }

  private static String calledName(KtCallExpression call) {
    KtExpression callee = call.getCalleeExpression();
    return callee == null ? "" : callee.getText();
  }

  private static boolean leaves(@Nullable KtExpression body) {
    KtExpression last = body;
    if (body instanceof KtBlockExpression block) {
      List<KtExpression> statements = block.getStatements();
      last = statements.isEmpty() ? null : statements.get(statements.size() - 1);
    }
    return last instanceof KtReturnExpression
        || last instanceof KtThrowExpression
        || last instanceof KtCallExpression call && "error".equals(calledName(call));
  }

  private static List<KtExpression> joined(@Nullable KtExpression condition, Object token) {
    if (condition == null) {
      return List.of();
    }
    KtExpression plain = KtPsiUtil.safeDeparenthesize(condition);
    return plain instanceof KtBinaryExpression binary && binary.getOperationToken() == token
        ? Operands.of(binary)
        : List.of(plain);
  }
}
