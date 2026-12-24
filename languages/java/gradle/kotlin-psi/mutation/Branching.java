package nitpicker.kotlinpsi.mutation;

import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.tree.IElementType;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpressionWithTypeRHS;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtIsExpression;
import org.jetbrains.kotlin.psi.KtLoopExpression;
import org.jetbrains.kotlin.psi.KtPostfixExpression;
import org.jetbrains.kotlin.psi.KtPrefixExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtSafeQualifiedExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;
import org.jetbrains.kotlin.psi.KtVisitorVoid;
import org.jetbrains.kotlin.psi.KtWhenCondition;
import org.jetbrains.kotlin.psi.KtWhenEntry;
import org.jetbrains.kotlin.psi.KtWhenExpression;
import org.jetbrains.kotlin.psi.KtWhileExpressionBase;

final class Branching extends KtVisitorVoid {
  private static final Set<String> INLINE_BRANCHING =
      Set.of(
          "map",
          "mapNotNull",
          "mapIndexed",
          "mapIndexedNotNull",
          "filter",
          "filterNot",
          "filterIndexed",
          "filterNotNull",
          "filterIsInstance",
          "forEach",
          "forEachIndexed",
          "onEach",
          "onEachIndexed",
          "any",
          "all",
          "none",
          "count",
          "find",
          "findLast",
          "first",
          "firstOrNull",
          "last",
          "lastOrNull",
          "single",
          "singleOrNull",
          "indexOfFirst",
          "indexOfLast",
          "sumOf",
          "sumBy",
          "fold",
          "foldIndexed",
          "reduce",
          "reduceOrNull",
          "flatMap",
          "flatMapIndexed",
          "associate",
          "associateBy",
          "associateWith",
          "groupBy",
          "partition",
          "takeWhile",
          "dropWhile",
          "repeat",
          "use",
          "require",
          "requireNotNull",
          "check",
          "checkNotNull",
          "assert",
          "getOrElse",
          "getOrPut",
          "takeIf",
          "takeUnless",
          "ifEmpty",
          "ifBlank",
          "coerceAtLeast",
          "coerceAtMost",
          "coerceIn",
          "maxOf",
          "minOf",
          "maxOfOrNull",
          "minOfOrNull",
          "maxByOrNull",
          "minByOrNull",
          "mapCatching",
          "recover",
          "getOrNull",
          "getOrDefault",
          "isNullOrBlank",
          "isNullOrEmpty",
          "isEmpty",
          "isNotEmpty",
          "isBlank",
          "isNotBlank",
          "orEmpty");
  private static final Set<IElementType> COMPARISONS =
      Set.of(
          KtTokens.LT,
          KtTokens.GT,
          KtTokens.LTEQ,
          KtTokens.GTEQ,
          KtTokens.EQEQ,
          KtTokens.EXCLEQ,
          KtTokens.EQEQEQ,
          KtTokens.EXCLEQEQEQ,
          KtTokens.ANDAND,
          KtTokens.OROR,
          KtTokens.ELVIS,
          KtTokens.IN_KEYWORD,
          KtTokens.NOT_IN);

  private final Spans spans;
  private final Set<String> projectInline;
  private final Set<Integer> lines = new TreeSet<>();
  private final Set<Integer> casts = new TreeSet<>();
  private final Set<Integer> otherLines = new TreeSet<>();
  private final Set<Integer> lastEntries = new TreeSet<>();

  Branching(Spans spans, Set<String> projectInline) {
    this.spans = spans;
    this.projectInline = projectInline;
  }

  List<Integer> branchingLines() {
    return new ArrayList<>(lines);
  }

  List<Integer> castLines() {
    return new ArrayList<>(casts);
  }

  List<Integer> exhaustiveLastEntryLines() {
    Set<Integer> only = new TreeSet<>(lastEntries);
    only.removeAll(otherLines);
    return new ArrayList<>(only);
  }

  @Override
  public void visitIfExpression(KtIfExpression expression) {
    mark(expression.getIfKeyword());
    markEnds(expression.getCondition());
  }

  @Override
  public void visitWhenExpression(KtWhenExpression expression) {
    mark(expression.getWhenKeyword());
    markEnds(expression.getSubjectExpression());
    KtWhenCondition alwaysTrue = lastOfExhaustive(expression);
    for (KtWhenEntry entry : expression.getEntries()) {
      if (entry.isElse()) {
        mark(entry.getElseKeyword());
      }
      markConditions(entry.getConditions(), alwaysTrue);
    }
  }

  private void markConditions(KtWhenCondition[] conditions, @Nullable KtWhenCondition alwaysTrue) {
    for (KtWhenCondition condition : conditions) {
      if (condition == alwaysTrue) {
        markLastEntry(condition);
      } else {
        markEnds(condition);
      }
    }
  }

  private static @Nullable KtWhenCondition lastOfExhaustive(KtWhenExpression expression) {
    List<KtWhenEntry> entries = expression.getEntries();
    if (entries.isEmpty()
        || expression.getSubjectExpression() == null
        || expression.getElseExpression() != null
        || !isUsedAsValue(expression)) {
      return null;
    }
    KtWhenCondition[] conditions = entries.get(entries.size() - 1).getConditions();
    return conditions.length == 0 ? null : conditions[conditions.length - 1];
  }

  private static boolean isUsedAsValue(KtWhenExpression expression) {
    PsiElement parent = expression.getParent();
    return parent instanceof KtDeclarationWithBody
        || parent instanceof KtProperty
        || parent instanceof KtReturnExpression
        || parent instanceof KtValueArgument;
  }

  @Override
  public void visitLoopExpression(KtLoopExpression loop) {
    mark(loop.getFirstChild());
    if (loop instanceof KtForExpression each) {
      markEnds(each.getLoopRange());
      markEnds(each.getLoopParameter());
    } else {
      markEnds(((KtWhileExpressionBase) loop).getCondition());
    }
  }

  @Override
  public void visitBinaryExpression(KtBinaryExpression expression) {
    if (COMPARISONS.contains(expression.getOperationToken())) {
      mark(expression.getOperationReference());
      markEnds(expression);
    }
  }

  @Override
  public void visitIsExpression(KtIsExpression expression) {
    mark(expression.getOperationReference());
  }

  @Override
  public void visitPrefixExpression(KtPrefixExpression expression) {
    if (expression.getOperationToken() == KtTokens.EXCL) {
      mark(expression.getOperationReference());
    }
  }

  @Override
  public void visitPostfixExpression(KtPostfixExpression expression) {
    if (expression.getOperationToken() == KtTokens.EXCLEXCL) {
      mark(expression.getOperationReference());
    }
  }

  @Override
  public void visitSafeQualifiedExpression(KtSafeQualifiedExpression expression) {
    mark(expression.getOperationTokenNode().getPsi());
  }

  @Override
  public void visitBinaryWithTypeRHSExpression(KtBinaryExpressionWithTypeRHS expression) {
    mark(expression.getOperationReference());
    if (expression.getOperationReference().getReferencedNameElementType() == KtTokens.AS_KEYWORD) {
      casts.add(spans.startLine(expression));
      casts.add(spans.endLine(expression));
    }
  }

  @Override
  public void visitCallExpression(KtCallExpression call) {
    KtExpression callee = call.getCalleeExpression();
    String name = callee.getText();
    if (INLINE_BRANCHING.contains(name) || projectInline.contains(name)) {
      mark(callee);
    }
  }

  private void mark(PsiElement element) {
    lines.add(spans.startLine(element));
    otherLines.add(spans.startLine(element));
  }

  private void markEnds(@Nullable PsiElement element) {
    if (element != null) {
      mark(element);
      lines.add(spans.endLineNotBeforeStart(element));
      otherLines.add(spans.endLineNotBeforeStart(element));
    }
  }

  private void markLastEntry(PsiElement element) {
    int start = spans.startLine(element);
    int end = spans.endLineNotBeforeStart(element);
    for (int line = start; line <= end; line++) {
      lastEntries.add(line);
    }
    lines.add(start);
    lines.add(end);
  }
}
