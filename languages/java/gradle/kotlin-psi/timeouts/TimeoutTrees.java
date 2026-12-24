package nitpicker.kotlinpsi.timeouts;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.isNamed;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Deque;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtClassInitializer;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;

final class TimeoutTrees {
  private static final int CHAIN_LIMIT = 16;
  private static final Set<String> STOPS =
      Set.of("cancel", "cancelAndJoin", "cancelChildren", "shutdownNow", "interrupt");

  private TimeoutTrees() {}

  static @Nullable KtExpression plain(@Nullable KtExpression expression) {
    return expression == null ? null : KtPsiUtil.safeDeparenthesize(expression);
  }

  static List<PsiElement> descendants(@Nullable PsiElement root, boolean nested) {
    List<PsiElement> found = new ArrayList<>();
    if (root == null) {
      return found;
    }
    Deque<PsiElement> pending = new ArrayDeque<>(List.of(root));
    while (!pending.isEmpty()) {
      PsiElement element = pending.pop();
      found.add(element);
      boolean inner =
          element != root
              && (element instanceof KtLambdaExpression
                  || element instanceof KtNamedFunction
                  || element instanceof KtClassOrObject);
      if (nested || !inner) {
        pending.addAll(Arrays.asList(element.getChildren()));
      }
    }
    return found;
  }

  static @Nullable String variableName(@Nullable KtExpression expression) {
    KtExpression bare = plain(expression);
    if (bare instanceof KtDotQualifiedExpression qualified
        && qualified.getReceiverExpression() instanceof KtThisExpression) {
      bare = qualified.getSelectorExpression();
    }
    return bare instanceof KtNameReferenceExpression name ? name.getReferencedName() : null;
  }

  static @Nullable String simpleName(@Nullable KtExpression expression) {
    KtExpression bare = plain(expression);
    if (bare instanceof KtQualifiedExpression qualified) {
      bare = qualified.getSelectorExpression();
    }
    return bare instanceof KtCallExpression call
        ? nameOf(call.getCalleeExpression())
        : nameOf(bare);
  }

  static @Nullable String rootName(KtExpression expression) {
    KtExpression current = plain(expression);
    for (int step = 0;
        step < CHAIN_LIMIT && current instanceof KtQualifiedExpression qualified;
        step++) {
      KtExpression receiver = plain(qualified.getReceiverExpression());
      current = receiver instanceof KtThisExpression ? qualified.getSelectorExpression() : receiver;
    }
    return simpleName(current);
  }

  static List<Object> stops(@Nullable PsiElement body) {
    List<Object> found = new ArrayList<>();
    for (PsiElement element : descendants(body, true)) {
      if (element instanceof KtQualifiedExpression qualified
          && qualified.getSelectorExpression() instanceof KtCallExpression selector
          && isNamed(selector.getCalleeExpression(), STOPS)) {
        List<KtValueArgument> arguments = selector.getValueArguments();
        KtExpression first = arguments.isEmpty() ? null : arguments.get(0).getArgumentExpression();
        found.add(
            m(
                "name",
                nameOf(selector.getCalleeExpression()),
                "receiver",
                variableName(qualified.getReceiverExpression()),
                "root",
                rootName(qualified.getReceiverExpression()),
                "argument",
                clip(first)));
      }
    }
    return found;
  }

  static boolean passesName(KtCallExpression call, @Nullable String name) {
    for (KtValueArgument argument : call.getValueArguments()) {
      if (name != null && name.equals(variableName(argument.getArgumentExpression()))) {
        return true;
      }
    }
    return false;
  }

  static @Nullable KtExpression chainRoot(@Nullable KtExpression start) {
    KtExpression current = plain(start);
    for (int step = 0; step < CHAIN_LIMIT; step++) {
      if (!(current instanceof KtQualifiedExpression qualified
          && plain(qualified.getReceiverExpression()) instanceof KtQualifiedExpression receiver)) {
        return current;
      }
      current = receiver;
    }
    return current;
  }

  static @Nullable KtDeclaration enclosingBody(PsiElement at) {
    for (PsiElement parent = at.getParent(); parent != null; parent = parent.getParent()) {
      if (parent instanceof KtNamedFunction
          || parent instanceof KtClassInitializer
          || parent instanceof KtPropertyAccessor) {
        return (KtDeclaration) parent;
      }
    }
    return null;
  }

  static @Nullable KtExpression localValue(String name, PsiElement at) {
    KtProperty declared = localProperty(name, at);
    return declared == null ? null : declared.getInitializer();
  }

  static @Nullable KtProperty localProperty(String name, PsiElement at) {
    int before = at.getTextRange().getStartOffset();
    KtProperty found = null;
    for (PsiElement element : descendants(enclosingBody(at), true)) {
      if (element instanceof KtProperty property
          && property.isLocal()
          && name.equals(property.getName())
          && property.getTextRange().getEndOffset() <= before) {
        found = property;
      }
    }
    return found;
  }
}
