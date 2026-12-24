package nitpicker.kotlinpsi.facts.predicates;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.facts.names.EnclosingName;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtParenthesizedExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtWhenExpression;
import org.jetbrains.kotlin.psi.ValueArgument;

public final class Predicates {
  private static final Set<String> COLLECTION_FACTORIES =
      Set.of(
          "setOf",
          "listOf",
          "arrayOf",
          "hashSetOf",
          "linkedSetOf",
          "sortedSetOf",
          "enumSetOf",
          "of");
  private static final Set<String> CONTAINS = Set.of("contains");
  private static final Set<Object> SAME = Set.of(KtTokens.EQEQ, KtTokens.EQEQEQ);
  private static final Set<Object> DIFFERENT = Set.of(KtTokens.EXCLEQ, KtTokens.EXCLEQEQEQ);

  private final FileContext context;
  private final Collected collected;

  private record Membership(PsiElement test, KtExpression subject, KtExpression collection) {}

  public Predicates(FileContext context, Collected collected) {
    this.context = context;
    this.collected = collected;
  }

  public void binary(KtBinaryExpression expression, @Nullable Frame frame) {
    Object token = expression.getOperationToken();
    if (Holder.isLogical(expression)) {
      if (!isPartOfChain(expression)) {
        chain(expression, frame);
      }
    } else if (token == KtTokens.IN_KEYWORD || token == KtTokens.NOT_IN) {
      membership(new Membership(expression, expression.getLeft(), expression.getRight()), frame);
    }
  }

  public void containsForm(KtDotQualifiedExpression expression, @Nullable Frame frame) {
    if (expression.getSelectorExpression() instanceof KtCallExpression call
        && Invocations.calls(call, CONTAINS)
        && call.getValueArguments().size() == 1) {
      KtExpression subject = call.getValueArguments().get(0).getArgumentExpression();
      membership(new Membership(expression, subject, expression.getReceiverExpression()), frame);
    }
  }

  public void when(KtWhenExpression expression, @Nullable Frame frame) {
    BooleanTable table = BooleanTable.of(expression);
    if (table != null) {
      KtExpression subject = expression.getSubjectExpression();
      Map<String, Object> fact = located("when", expression, frame);
      fact.put("holder", table.returned() ? Holder.RETURN : Holder.of(expression));
      fact.putAll(subjectOf(subject));
      fact.put("elements", table.elements());
      collected.add(Kind.PREDICATES, fact);
    }
  }

  private static boolean isPartOfChain(KtBinaryExpression expression) {
    return PsiTreeUtil.skipParentsOfType(expression, KtParenthesizedExpression.class)
            instanceof KtBinaryExpression parent
        && parent.getOperationToken() == expression.getOperationToken();
  }

  private void chain(KtBinaryExpression expression, @Nullable Frame frame) {
    boolean negated = expression.getOperationToken() == KtTokens.ANDAND;
    Set<Object> wanted = negated ? DIFFERENT : SAME;
    List<KtExpression> operands = Operands.of(expression);
    if (!operands.stream().allMatch(operand -> isComparison(operand, wanted))) {
      return;
    }
    Map<String, Object> fact = located("chain", expression, frame);
    fact.put("negated", negated);
    fact.put("holder", Holder.of(expression));
    fact.put("comparisons", operands.stream().map(Predicates::sidesOf).toList());
    collected.add(Kind.PREDICATES, fact);
  }

  private static boolean isComparison(KtExpression operand, Set<Object> wanted) {
    return operand instanceof KtBinaryExpression comparison
        && wanted.contains(comparison.getOperationToken());
  }

  private static Map<String, Object> sidesOf(KtExpression operand) {
    KtBinaryExpression comparison = (KtBinaryExpression) operand;
    KtExpression left = comparison.getLeft();
    KtExpression right = comparison.getRight();
    return m(
        "left",
        clip(left),
        "leftStable",
        Operands.isStable(left),
        "right",
        clip(right),
        "rightStable",
        Operands.isStable(right));
  }

  private void membership(Membership membership, @Nullable Frame frame) {
    KtCallExpression factory = factoryIn(membership.collection());
    if (factory == null) {
      return;
    }
    Map<String, Object> fact = located("membership", membership.test(), frame);
    fact.put("holder", Holder.of(membership.test()));
    fact.putAll(subjectOf(membership.subject()));
    fact.put("elements", elementsOf(factory));
    fact.put("factory", clip(Psi.receiverOf(factory)));
    collected.add(Kind.PREDICATES, fact);
  }

  private static @Nullable KtCallExpression factoryIn(KtExpression collection) {
    KtExpression plain = KtPsiUtil.safeDeparenthesize(collection);
    KtExpression selected =
        plain instanceof KtDotQualifiedExpression dotted ? dotted.getSelectorExpression() : plain;
    return selected instanceof KtCallExpression call
            && Invocations.calls(call, COLLECTION_FACTORIES)
        ? call
        : null;
  }

  private static List<Object> elementsOf(KtCallExpression factory) {
    List<Object> elements = new ArrayList<>();
    for (ValueArgument argument : factory.getValueArguments()) {
      elements.add(clip(argument.getArgumentExpression()));
    }
    return elements;
  }

  private Map<String, Object> located(String kind, PsiElement test, @Nullable Frame frame) {
    return m(
        "kind", kind, "line", context.startLine(test), "symbol", EnclosingName.of(frame, test));
  }

  private static Map<String, Object> subjectOf(KtExpression subject) {
    return m("subject", clip(subject), "subjectStable", Operands.isStable(subject));
  }
}
