package nitpicker.kotlinpsi.coroutines;

import static nitpicker.kotlinpsi.syntax.Psi.isNamed;
import static nitpicker.kotlinpsi.syntax.Shapes.isOperation;
import static nitpicker.kotlinpsi.syntax.Shapes.nameOrCallee;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;

final class Contexts {
  enum Kind {
    OFFLOADED,
    SHARED,
    NONE
  }

  private static final Set<String> SHARED_DISPATCHERS = Set.of("Default", "Main", "Unconfined");
  private static final Set<String> DISPATCHER_SUFFIXES = Set.of("immediate", "limitedParallelism");
  private static final Set<String> ELEMENT_NAMES =
      Set.of("NonCancellable", "EmptyCoroutineContext");
  private static final Set<String> ELEMENT_CALLS =
      Set.of("CoroutineName", "Job", "SupervisorJob", "CoroutineExceptionHandler");
  private static final Set<String> ELEMENT_TYPES =
      Set.of(
          "Job", "CompletableJob", "CoroutineName", "CoroutineExceptionHandler", "NonCancellable");

  private Contexts() {}

  static Kind of(@Nullable KtExpression context) {
    Deque<KtExpression> pending = new ArrayDeque<>();
    if (context != null) {
      pending.push(context);
    }
    Kind kind = Kind.NONE;
    while (kind == Kind.NONE && !pending.isEmpty()) {
      KtExpression element = KtPsiUtil.safeDeparenthesize(pending.pop());
      if (element instanceof KtBinaryExpression binary && isOperation(binary, KtTokens.PLUS)) {
        pending.push(binary.getLeft());
        pending.push(binary.getRight());
      } else {
        kind = element(element);
      }
    }
    return kind;
  }

  private static Kind element(KtExpression element) {
    String dispatcher = dispatchersMember(element);
    if (dispatcher != null) {
      return SHARED_DISPATCHERS.contains(dispatcher) ? Kind.SHARED : Kind.OFFLOADED;
    }
    if (isNamed(element, ELEMENT_NAMES)) {
      return Kind.NONE;
    }
    if (element instanceof KtCallExpression call
        && isNamed(call.getCalleeExpression(), ELEMENT_CALLS)) {
      return Kind.NONE;
    }
    String type = ReceiverTypes.simpleOf(element);
    return type != null && ELEMENT_TYPES.contains(type) ? Kind.NONE : Kind.OFFLOADED;
  }

  private static @Nullable String dispatchersMember(KtExpression element) {
    KtExpression current = element;
    while (current instanceof KtDotQualifiedExpression dotted
        && keepsDispatcher(dotted)
        && !(dotted.getReceiverExpression() instanceof KtNameReferenceExpression)) {
      current = dotted.getReceiverExpression();
    }
    if (current instanceof KtDotQualifiedExpression dotted
        && dotted.getReceiverExpression() instanceof KtNameReferenceExpression owner
        && "Dispatchers".equals(owner.getReferencedName())) {
      return nameOrCallee(dotted.getSelectorExpression());
    }
    return null;
  }

  private static boolean keepsDispatcher(KtDotQualifiedExpression dotted) {
    String name = nameOrCallee(dotted.getSelectorExpression());
    return name != null && DISPATCHER_SUFFIXES.contains(name);
  }
}
