package nitpicker.kotlinpsi.bodies.calls;

import static nitpicker.kotlinpsi.syntax.Psi.clip;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Predicate;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtReturnExpression;

public final class Chain {
  private static final int LIMIT = 12;
  private static final String ASSIGNED_TO = "assignedTo";

  private final Predicate<KtCallExpression> throwing;
  private final Map<String, @Nullable Object> data = new LinkedHashMap<>();

  private Chain(Predicate<KtCallExpression> throwing) {
    this.throwing = throwing;
  }

  public static Map<String, @Nullable Object> of(
      KtExpression first, Predicate<KtCallExpression> throwing) {
    Chain chain = new Chain(throwing);
    KtExpression whole = chain.follow(first);
    chain.fallback(whole);
    chain.place(whole);
    chain.target(whole);
    return chain.data;
  }

  private KtExpression follow(KtExpression first) {
    List<Object> after = new ArrayList<>();
    List<Object> afterThrowing = new ArrayList<>();
    KtExpression outer = first;
    while (outer.getParent() instanceof KtQualifiedExpression qualified) {
      outer = qualified;
      KtExpression selector = qualified.getSelectorExpression();
      String next = Shapes.nameOrCallee(selector);
      if (next != null && after.size() < LIMIT) {
        after.add(next);
        afterThrowing.addAll(isThrowing(selector) ? List.of(next) : List.of());
      }
    }
    data.put("after", after.isEmpty() ? null : after);
    data.put("afterThrowing", afterThrowing.isEmpty() ? null : afterThrowing);
    return outer;
  }

  private boolean isThrowing(KtExpression selector) {
    return selector instanceof KtCallExpression call && throwing.test(call);
  }

  private void fallback(KtExpression whole) {
    if (whole.getParent() instanceof KtBinaryExpression elvis
        && elvis.getLeft() == whole
        && elvis.getOperationToken() == KtTokens.ELVIS) {
      data.put("elvis", clip(elvis.getRight()));
    }
  }

  private void place(KtExpression whole) {
    boolean statement = whole.getParent() instanceof KtBlockExpression;
    KtExpression settled = Positions.settled(whole);
    boolean branch = !statement && Positions.statementPosition(settled);
    data.put("statement", statement ? true : null);
    data.put("branch", branch ? true : null);
    data.put("result", Positions.lambdaResult(settled) ? true : null);
    data.put("returned", returned(whole) ? true : null);
  }

  private static boolean returned(KtExpression whole) {
    PsiElement parent = whole.getParent();
    return parent instanceof KtReturnExpression || parent instanceof KtDeclarationWithBody;
  }

  private void target(KtExpression whole) {
    PsiElement parent = whole.getParent();
    if (parent instanceof KtProperty property) {
      data.put(ASSIGNED_TO, property.getName());
    } else if (parent instanceof KtBinaryExpression assignment
        && assignment.getRight() == whole
        && assignment.getOperationToken() == KtTokens.EQ) {
      data.put(ASSIGNED_TO, clip(assignment.getLeft()));
    }
  }
}
