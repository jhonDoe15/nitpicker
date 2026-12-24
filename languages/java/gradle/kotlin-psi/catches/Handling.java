package nitpicker.kotlinpsi.catches;

import static nitpicker.kotlinpsi.syntax.Psi.isNamed;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;

import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;
import nitpicker.kotlinpsi.bodies.Throwing;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;

final class Handling {
  private static final Set<String> LOG_LEVELS =
      Set.of(
          "trace", "debug", "info", "warn", "warning", "error", "fatal", "severe", "fine", "finer",
          "finest", "config", "log", "atTrace", "atDebug", "atInfo", "atWarn", "atError", "v", "d",
          "i", "w", "e", "wtf");
  private static final List<Pattern> LOGGER_NAMES =
      List.of(
          Pattern.compile("^(?:log|logger)$", Pattern.CASE_INSENSITIVE),
          Pattern.compile("[a-z0-9](?:Log|Logger)$"),
          Pattern.compile("_(?:log|logger)$", Pattern.CASE_INSENSITIVE));
  private static final Set<String> CONSOLE = Set.of("print", "println", "printf", "format");
  private static final String STACK_TRACE = "printStackTrace";
  private static final Set<String> CONSOLE_OWNERS = Set.of("System.out", "System.err");
  private static final Set<String> THREADS = Set.of("Thread", "java.lang.Thread");
  private static final Set<String> ONCE =
      Set.of(
          "run",
          "let",
          "also",
          "apply",
          "with",
          "use",
          "synchronized",
          "withLock",
          "withContext",
          "coroutineScope",
          "supervisorScope");

  private final String caught;
  private final boolean cancellation;
  private final Throwing throwing;

  Handling(String caught, boolean cancellation, Throwing throwing) {
    this.caught = caught;
    this.cancellation = cancellation;
    this.throwing = throwing;
  }

  boolean stops(KtCallExpression call) {
    return throwing.fails(call) || restores(call) || handsOff(call);
  }

  static @Nullable KtLambdaExpression onceLambda(KtCallExpression call) {
    List<KtLambdaArgument> lambdas = call.getLambdaArguments();
    return lambdas.size() == 1 && isNamed(call.getCalleeExpression(), ONCE)
        ? lambdas.get(0).getLambdaExpression()
        : null;
  }

  private boolean restores(KtCallExpression call) {
    String name = Shapes.calledName(call);
    if (cancellation) {
      return "ensureActive".equals(name);
    }
    if (!("interrupt".equals(name) && call.getValueArguments().isEmpty())) {
      return false;
    }
    KtExpression receiver = receiverOf(call);
    return (receiver == null || receiver instanceof KtThisExpression)
        ? insideThread(call)
        : isCurrentThread(receiver);
  }

  private static boolean isCurrentThread(KtExpression thread) {
    return Shapes.selected(thread) instanceof KtCallExpression current
        && "currentThread".equals(Shapes.calledName(current))
        && current.getValueArguments().isEmpty()
        && (!(thread instanceof KtQualifiedExpression qualified)
            || THREADS.contains(qualified.getReceiverExpression().getText()));
  }

  private static boolean insideThread(PsiElement element) {
    KtClass owner = PsiTreeUtil.getParentOfType(element, KtClass.class);
    return owner != null
        && owner.getSuperTypeListEntries().stream()
            .anyMatch(entry -> THREADS.contains(entry.getTypeReference().getText()));
  }

  private boolean handsOff(KtCallExpression call) {
    if (reporting(call) || !passesCaught(call)) {
      return false;
    }
    PsiElement up = call.getParent();
    while (up != null && !(up instanceof KtCatchClause || up instanceof KtDeclarationWithBody)) {
      if (up instanceof KtCallExpression outer && reporting(outer)) {
        return false;
      }
      up = up.getParent();
    }
    return true;
  }

  private boolean passesCaught(KtCallExpression call) {
    for (KtValueArgument argument : call.getValueArguments()) {
      KtExpression expression = KtPsiUtil.safeDeparenthesize(argument.getArgumentExpression());
      if (caught.equals(nameOf(expression))) {
        return true;
      }
    }
    return false;
  }

  private static boolean reporting(KtCallExpression call) {
    String name = Shapes.calledName(call);
    KtExpression receiver = receiverOf(call);
    if (isNamed(call.getCalleeExpression(), CONSOLE)) {
      return receiver == null
          ? !"format".equals(name)
          : CONSOLE_OWNERS.contains(receiver.getText());
    }
    return STACK_TRACE.equals(name)
        || (isNamed(call.getCalleeExpression(), LOG_LEVELS)
            && isLogger(nameOf(Shapes.selected(receiver))));
  }

  private static boolean isLogger(@Nullable String owner) {
    return owner != null
        && LOGGER_NAMES.stream().anyMatch(pattern -> pattern.matcher(owner).find());
  }
}
