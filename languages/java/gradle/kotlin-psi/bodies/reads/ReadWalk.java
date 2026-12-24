package nitpicker.kotlinpsi.bodies.reads;

import static nitpicker.kotlinpsi.syntax.Psi.isNamed;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.BiConsumer;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtArrayAccessExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableReferenceExpression;
import org.jetbrains.kotlin.psi.KtClassLiteralExpression;
import org.jetbrains.kotlin.psi.KtConstantExpression;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtIfExpression;
import org.jetbrains.kotlin.psi.KtIsExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtObjectLiteralExpression;
import org.jetbrains.kotlin.psi.KtPrefixExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtReturnExpression;
import org.jetbrains.kotlin.psi.KtStringTemplateEntry;
import org.jetbrains.kotlin.psi.KtStringTemplateEntryWithExpression;
import org.jetbrains.kotlin.psi.KtStringTemplateExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtThrowExpression;
import org.jetbrains.kotlin.psi.KtTypeArgumentList;
import org.jetbrains.kotlin.psi.KtTypeReference;
import org.jetbrains.kotlin.psi.KtWhenEntry;
import org.jetbrains.kotlin.psi.KtWhenExpression;
import org.jetbrains.kotlin.psi.ValueArgument;

public final class ReadWalk {
  private static final Set<String> RESULT_HOSTS =
      Set.of(
          "let",
          "run",
          "with",
          "use",
          "map",
          "mapNotNull",
          "flatMap",
          "mapIndexed",
          "mapIndexedNotNull",
          "firstNotNullOf",
          "firstNotNullOfOrNull");
  private static final Set<String> KEEP_HOSTS =
      Set.of(
          "also",
          "apply",
          "takeIf",
          "takeUnless",
          "onEach",
          "filter",
          "filterNot",
          "filterIndexed",
          "sortedBy",
          "sortedByDescending",
          "distinctBy",
          "forEach",
          "forEachIndexed",
          "first",
          "firstOrNull",
          "last",
          "lastOrNull",
          "find",
          "single",
          "singleOrNull",
          "any",
          "all",
          "none",
          "count");
  private static final Set<String> LOOKUPS =
      Set.of("get", "getValue", "getOrDefault", "getOrElse", "getOrPut", "containsKey");
  private static final Set<Object> TESTS =
      Set.of(
          KtTokens.EQEQ,
          KtTokens.EXCLEQ,
          KtTokens.EQEQEQ,
          KtTokens.EXCLEQEQEQ,
          KtTokens.LT,
          KtTokens.GT,
          KtTokens.LTEQ,
          KtTokens.GTEQ,
          KtTokens.ANDAND,
          KtTokens.OROR,
          KtTokens.IN_KEYWORD,
          KtTokens.NOT_IN);
  private static final List<Class<? extends PsiElement>> SKIPPED =
      List.of(
          KtDeclaration.class,
          KtObjectLiteralExpression.class,
          KtTypeReference.class,
          KtTypeArgumentList.class,
          KtReturnExpression.class,
          KtThrowExpression.class,
          KtIsExpression.class,
          KtClassLiteralExpression.class,
          KtLambdaExpression.class,
          KtConstantExpression.class);

  private final BiConsumer<KtLambdaExpression, Map<String, Object>> pending;
  private final List<Object> found = new ArrayList<>();

  private ReadWalk(BiConsumer<KtLambdaExpression, Map<String, Object>> pending) {
    this.pending = pending;
  }

  public static List<Object> of(
      PsiElement root, BiConsumer<KtLambdaExpression, Map<String, Object>> pending) {
    ReadWalk walk = new ReadWalk(pending);
    walk.walk(root, ReadContext.EMPTY);
    return walk.found;
  }

  private void walk(@Nullable PsiElement element, ReadContext context) {
    if (element != null && SKIPPED.stream().noneMatch(type -> type.isInstance(element))) {
      visit(element, context);
    }
  }

  private void visit(PsiElement element, ReadContext context) {
    if (element instanceof KtNameReferenceExpression name) {
      found.add(context.read(name.getReferencedName(), member(name)));
    } else if (element instanceof KtThisExpression self) {
      found.add(context.read("this", member(self)));
    } else if (element instanceof KtQualifiedExpression qualified) {
      qualified(qualified, context);
    } else if (element instanceof KtCallExpression call) {
      call(call, false, context);
    } else {
      combined(element, context);
    }
  }

  private void combined(PsiElement element, ReadContext context) {
    if (element instanceof KtBinaryExpression binary) {
      binary(binary, context);
    } else if (element instanceof KtStringTemplateExpression template) {
      template(template, context);
    } else if (element instanceof KtIfExpression branch) {
      walk(branch.getThen(), context);
      walk(branch.getElse(), context);
    } else if (element instanceof KtWhenExpression choice) {
      for (KtWhenEntry entry : choice.getEntries()) {
        walk(entry.getExpression(), context);
      }
    } else {
      nested(element, context);
    }
  }

  private void nested(PsiElement element, ReadContext context) {
    if (element instanceof KtArrayAccessExpression access) {
      walk(access.getArrayExpression(), context);
    } else if (element instanceof KtBlockExpression block) {
      walk(Shapes.lastStatement(block), context);
    } else if (element instanceof KtCallableReferenceExpression reference) {
      walk(reference.getReceiverExpression(), context);
    } else {
      children(element, context);
    }
  }

  private void children(PsiElement element, ReadContext context) {
    if (element instanceof KtPrefixExpression prefix
        && prefix.getOperationToken() == KtTokens.EXCL) {
      return;
    }
    for (PsiElement child : element.getChildren()) {
      walk(child, context);
    }
  }

  private void qualified(KtQualifiedExpression qualified, ReadContext context) {
    if (!(qualified.getSelectorExpression() instanceof KtCallExpression call)) {
      walk(qualified.getReceiverExpression(), context);
      return;
    }
    if (!yieldsLambda(call)) {
      walk(qualified.getReceiverExpression(), context);
    }
    call(call, true, context);
  }

  private static boolean yieldsLambda(KtCallExpression call) {
    return isNamed(call.getCalleeExpression(), RESULT_HOSTS)
        && !call.getLambdaArguments().isEmpty();
  }

  private void call(KtCallExpression call, boolean qualified, ReadContext context) {
    boolean onlyLambda = !qualified && yieldsLambda(call);
    KtExpression key =
        qualified && isNamed(call.getCalleeExpression(), LOOKUPS) ? firstArgument(call) : null;
    for (ValueArgument argument : call.getValueArguments()) {
      KtExpression expression = argument.getArgumentExpression();
      if (expression instanceof KtLambdaExpression lambda) {
        lambda(call, lambda, context);
      } else if (!onlyLambda && expression != key) {
        walk(expression, context.call(Shapes.calledName(call)));
      }
    }
  }

  private static @Nullable KtExpression firstArgument(KtCallExpression call) {
    List<? extends ValueArgument> arguments = call.getValueArguments();
    return arguments.isEmpty() ? null : arguments.get(0).getArgumentExpression();
  }

  private void lambda(KtCallExpression call, KtLambdaExpression lambda, ReadContext context) {
    if (!isNamed(call.getCalleeExpression(), KEEP_HOSTS)) {
      Map<String, Object> read = context.read(null, null);
      pending.accept(lambda, read);
      found.add(read);
    }
  }

  private void binary(KtBinaryExpression binary, ReadContext context) {
    Object token = binary.getOperationToken();
    if (token == KtTokens.PLUS) {
      concatenation(binary, context);
    } else if (!TESTS.contains(token)) {
      walk(binary.getLeft(), context);
      walk(binary.getRight(), context);
    }
  }

  private void concatenation(KtBinaryExpression binary, ReadContext context) {
    StringBuilder text = new StringBuilder();
    boolean literal = true;
    for (KtExpression operand : operands(binary)) {
      walk(operand, literal ? context.prefix(text.toString()) : context);
      if (Texts.isLiteral(operand)) {
        text.append(Texts.of((KtStringTemplateExpression) operand));
      } else {
        literal = false;
      }
    }
  }

  private static Deque<KtExpression> operands(KtBinaryExpression binary) {
    Deque<KtExpression> operands = new ArrayDeque<>();
    KtExpression current = binary;
    while (current instanceof KtBinaryExpression plus
        && plus.getOperationToken() == KtTokens.PLUS) {
      operands.addFirst(plus.getRight());
      current = plus.getLeft();
    }
    operands.addFirst(current);
    return operands;
  }

  private void template(KtStringTemplateExpression template, ReadContext context) {
    StringBuilder text = new StringBuilder();
    boolean literal = true;
    for (KtStringTemplateEntry entry : template.getEntries()) {
      if (entry instanceof KtStringTemplateEntryWithExpression) {
        walk(entry.getExpression(), literal ? context.prefix(text.toString()) : context);
        literal = false;
      } else {
        text.append(Texts.of(entry));
      }
    }
  }

  private static @Nullable String member(KtExpression root) {
    PsiElement parent = root.getParent();
    if (parent instanceof KtQualifiedExpression qualified) {
      return Shapes.nameOrCallee(qualified.getSelectorExpression());
    }
    if (parent instanceof KtArrayAccessExpression) {
      return "get";
    }
    return parent instanceof KtCallableReferenceExpression reference
        ? nameOf(reference.getCallableReference())
        : null;
  }
}
