package nitpicker.kotlinpsi.metrics;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Deque;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.input.ParsedSource;
import nitpicker.kotlinpsi.syntax.Lines;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.lang.ASTNode;
import org.jetbrains.kotlin.com.intellij.psi.PsiComment;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.PsiWhiteSpace;
import org.jetbrains.kotlin.com.intellij.psi.tree.TokenSet;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBreakExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtContainerNodeForControlStructureBody;
import org.jetbrains.kotlin.psi.KtContinueExpression;
import org.jetbrains.kotlin.psi.KtFunction;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtLoopExpression;
import org.jetbrains.kotlin.psi.KtNamedDeclaration;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameterList;
import org.jetbrains.kotlin.psi.KtThrowExpression;
import org.jetbrains.kotlin.psi.KtTreeVisitorVoid;
import org.jetbrains.kotlin.psi.KtTryExpression;
import org.jetbrains.kotlin.psi.KtWhenExpression;

/**
 * The counts of the detekt rules whose message leaves the count out, measured the way detekt 1.23
 * measures them and placed where detekt reports them, so a legacy finding can be held at its base
 * count.
 */
public final class DetektCounts {
  private static final Set<String> NESTING_CALLS =
      Set.of("run", "let", "apply", "with", "use", "forEach");
  private static final TokenSet LOOP_KEYWORDS =
      TokenSet.create(KtTokens.FOR_KEYWORD, KtTokens.WHILE_KEYWORD, KtTokens.DO_KEYWORD);

  private final ParsedSource source;
  private final Lines lines;
  private final List<Object> entries = new ArrayList<>();

  private DetektCounts(ParsedSource source) {
    this.source = source;
    this.lines = new Lines(source.text());
  }

  public static List<Object> of(ParsedSource source) {
    DetektCounts counts = new DetektCounts(source);
    counts.all(KtNamedFunction.class).forEach(counts::function);
    counts.all(KtFunction.class).forEach(counts::parameters);
    counts.all(KtLoopExpression.class).forEach(counts::loop);
    counts.all(KtClassOrObject.class).forEach(counts::type);
    return counts.entries;
  }

  private <T extends PsiElement> Collection<T> all(Class<T> kind) {
    return PsiTreeUtil.findChildrenOfType(source.file(), kind);
  }

  private void function(KtNamedFunction function) {
    if (!function.hasModifier(KtTokens.OVERRIDE_KEYWORD)) {
      int thrown = throwsOf(function);
      if (thrown > 0) {
        add("ThrowsCount", named(function), thrown);
      }
    }
    NestedBlocks blocks = new NestedBlocks();
    function.accept(blocks);
    if (blocks.deepest > 1) {
      add("NestedBlockDepth", named(function), blocks.deepest);
    }
  }

  private void parameters(KtFunction function) {
    KtParameterList parameters = function.getValueParameterList();
    if (parameters != null && parameters.getParameters().size() > 1) {
      add("LongParameterList", parameters, parameters.getParameters().size());
    }
  }

  private void loop(KtLoopExpression loop) {
    PsiElement keyword = loop.getNode().findChildByType(LOOP_KEYWORDS).getPsi();
    int jumps = jumps(loop.getBody());
    if (jumps > 0) {
      add("LoopWithTooManyJumpStatements", keyword, jumps);
    }
  }

  private void type(KtClassOrObject type) {
    int own = linesOf(type);
    for (KtClassOrObject nested : PsiTreeUtil.findChildrenOfType(type, KtClassOrObject.class)) {
      boolean direct = PsiTreeUtil.getParentOfType(nested, KtClassOrObject.class, true) == type;
      own -= direct ? linesOf(nested) : 0;
    }
    add("LargeClass", named(type), own);
  }

  private static int throwsOf(KtNamedFunction function) {
    int count = 0;
    for (KtThrowExpression thrown :
        PsiTreeUtil.findChildrenOfType(
            function.getBodyBlockExpression(), KtThrowExpression.class)) {
      count += PsiTreeUtil.getParentOfType(thrown, KtNamedFunction.class, true) == function ? 1 : 0;
    }
    return count;
  }

  private static int jumps(@Nullable PsiElement body) {
    int count = 0;
    Deque<PsiElement> pending = new ArrayDeque<>();
    if (body != null) {
      pending.push(body);
    }
    while (!pending.isEmpty()) {
      PsiElement element = pending.pop();
      count +=
          element instanceof KtBreakExpression || element instanceof KtContinueExpression ? 1 : 0;
      if (!(element instanceof KtLoopExpression)) {
        pending.addAll(Arrays.asList(element.getChildren()));
      }
    }
    return count;
  }

  private static PsiElement named(KtNamedDeclaration declaration) {
    PsiElement identifier = declaration.getNameIdentifier();
    return identifier == null ? declaration : identifier;
  }

  private int linesOf(PsiElement element) {
    Set<Integer> code = new HashSet<>();
    Deque<ASTNode> pending = new ArrayDeque<>(List.of(element.getNode()));
    while (!pending.isEmpty()) {
      ASTNode node = pending.pop();
      ASTNode[] children = node.getChildren(null);
      if (children.length == 0) {
        code.add(lines.index(node.getStartOffset()));
      }
      pending.addAll(Arrays.stream(children).filter(DetektCounts::isCode).toList());
    }
    return code.size();
  }

  private static boolean isCode(ASTNode node) {
    return !(node.getPsi() instanceof PsiWhiteSpace || node.getPsi() instanceof PsiComment);
  }

  private void add(String rule, PsiElement at, int value) {
    int offset = at.getTextRange().getStartOffset();
    entries.add(
        m(
            "file",
            source.relative(),
            "rule",
            rule,
            "line",
            lines.index(offset) + 1,
            "column",
            offset - source.text().lastIndexOf('\n', offset - 1),
            "value",
            value));
  }

  private static final class NestedBlocks extends KtTreeVisitorVoid {
    private int depth;
    private int deepest;

    private void inside(Runnable visit) {
      depth += 1;
      deepest = Math.max(deepest, depth);
      visit.run();
      depth -= 1;
    }

    @Override
    public void visitIfExpression(KtIfExpression expression) {
      if (expression.getParent() instanceof KtContainerNodeForControlStructureBody) {
        super.visitIfExpression(expression);
      } else {
        inside(() -> super.visitIfExpression(expression));
      }
    }

    @Override
    public void visitLoopExpression(KtLoopExpression expression) {
      inside(() -> super.visitLoopExpression(expression));
    }

    @Override
    public void visitWhenExpression(KtWhenExpression expression) {
      inside(() -> super.visitWhenExpression(expression));
    }

    @Override
    public void visitTryExpression(KtTryExpression expression) {
      inside(() -> super.visitTryExpression(expression));
    }

    @Override
    public void visitCallExpression(KtCallExpression expression) {
      if (!NESTING_CALLS.contains(expression.getCalleeExpression().getText())) {
        return;
      }
      if (expression.getLambdaArguments().isEmpty()) {
        super.visitCallExpression(expression);
      } else {
        inside(() -> super.visitCallExpression(expression));
      }
    }
  }
}
