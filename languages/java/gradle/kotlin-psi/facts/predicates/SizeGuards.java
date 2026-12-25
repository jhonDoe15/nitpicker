package nitpicker.kotlinpsi.facts.predicates;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtConstantExpression;
import org.jetbrains.kotlin.psi.KtDestructuringDeclaration;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtThrowExpression;

public final class SizeGuards {
  private static final long MOST_AT_ONCE = 100;
  private static final Pattern MEASURE =
      Pattern.compile("(?:this\\.)?([\\p{L}_][\\p{L}\\p{N}_]*)\\??\\.(?:size|length|count\\(\\))");
  private static final Pattern MEASURED = Pattern.compile("\\.(?:size|length)\\b|\\.count\\(");
  private static final Set<String> REQUIRING = Set.of("require", "check");
  private static final Set<String> GROWING =
      Set.of("add", "addAll", "addFirst", "addLast", "put", "putAll", "plusAssign", "offer", "push");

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
      List<KtExpression> later = statements.subList(index + 1, statements.size());
      for (String name : guarded(statements.get(index))) {
        if (later.stream().noneMatch(statement -> writes(statement, name))) {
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
        addBounded(names, condition, true);
      }
    } else if (statement instanceof KtCallExpression call
        && call.getCalleeExpression() != null
        && REQUIRING.contains(call.getCalleeExpression().getText())
        && !call.getValueArguments().isEmpty()) {
      KtExpression required = call.getValueArguments().get(0).getArgumentExpression();
      for (KtExpression condition : joined(required, KtTokens.ANDAND)) {
        addBounded(names, condition, false);
      }
    }
    return names;
  }

  private static boolean leaves(@Nullable KtExpression body) {
    KtExpression last = body;
    if (body instanceof KtBlockExpression block) {
      List<KtExpression> statements = block.getStatements();
      last = statements.isEmpty() ? null : statements.get(statements.size() - 1);
    }
    return last instanceof KtReturnExpression
        || last instanceof KtThrowExpression
        || last instanceof KtCallExpression call
            && call.getCalleeExpression() != null
            && "error".equals(call.getCalleeExpression().getText());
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

  private static void addBounded(List<String> names, KtExpression condition, boolean rejects) {
    if (!(condition instanceof KtBinaryExpression comparison)) {
      return;
    }
    Object token = comparison.getOperationToken();
    boolean greater = token == KtTokens.GT || token == KtTokens.GTEQ;
    boolean less = token == KtTokens.LT || token == KtTokens.LTEQ;
    if (!greater && !less) {
      return;
    }
    boolean measuredLeft = greater == rejects;
    KtExpression measured = measuredLeft ? comparison.getLeft() : comparison.getRight();
    KtExpression limit = measuredLeft ? comparison.getRight() : comparison.getLeft();
    if (measured == null || limit == null || MEASURED.matcher(limit.getText()).find()) {
      return;
    }
    var owner = MEASURE.matcher(measured.getText());
    boolean inclusive = token == (rejects ? KtTokens.GTEQ : KtTokens.LTEQ);
    boolean strictRequirement = !rejects && !inclusive;
    long most = MOST_AT_ONCE + ((rejects ? inclusive : strictRequirement) ? 1 : 0);
    if (owner.matches() && numbers(limit).stream().allMatch(n -> n > 1 && n <= most)) {
      names.add(owner.group(1));
    }
  }

  private static List<Long> numbers(KtExpression limit) {
    KtExpression plain = KtPsiUtil.safeDeparenthesize(limit);
    Long written = valueOf(plain);
    if (written != null) {
      return List.of(written);
    }
    String name = plain.getText().substring(plain.getText().lastIndexOf('.') + 1);
    return PsiTreeUtil.findChildrenOfType(plain.getContainingFile(), KtProperty.class).stream()
        .filter(property -> name.equals(property.getName()) && property.getInitializer() != null)
        .map(property -> valueOf(property.getInitializer()))
        .filter(value -> value != null)
        .toList();
  }

  private static @Nullable Long valueOf(KtExpression expression) {
    if (expression instanceof KtConstantExpression constant) {
      String text = constant.getText().replace("_", "").replace("L", "");
      try {
        return Long.decode(text);
      } catch (NumberFormatException notWhole) {
        return null;
      }
    }
    if (expression instanceof KtBinaryExpression product
        && product.getOperationToken() == KtTokens.MUL
        && product.getLeft() != null
        && product.getRight() != null) {
      Long left = valueOf(product.getLeft());
      Long right = valueOf(product.getRight());
      return left == null || right == null ? null : left * right;
    }
    return null;
  }

  private static boolean writes(KtExpression statement, String name) {
    List<KtExpression> inside =
        new ArrayList<>(PsiTreeUtil.findChildrenOfType(statement, KtExpression.class));
    inside.add(statement);
    return inside.stream().anyMatch(expression -> isWrite(expression, name));
  }

  private static boolean isWrite(KtExpression expression, String name) {
    if (expression instanceof KtBinaryExpression assignment) {
      return KtTokens.ALL_ASSIGNMENTS.contains(assignment.getOperationToken())
          && assignment.getLeft() != null
          && name.equals(assignment.getLeft().getText());
    }
    if (expression instanceof KtProperty property) {
      return name.equals(property.getName());
    }
    return expression instanceof KtDotQualifiedExpression dotted
        && name.equals(dotted.getReceiverExpression().getText())
        && dotted.getSelectorExpression() instanceof KtCallExpression call
        && call.getCalleeExpression() != null
        && GROWING.contains(call.getCalleeExpression().getText());
  }
}
