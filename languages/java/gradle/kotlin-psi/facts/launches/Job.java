package nitpicker.kotlinpsi.facts.launches;

import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;

record Job(KtCallExpression launch, KtLambdaExpression block) {
  private static final Set<String> ALL = Set.of("joinAll", "awaitAll");
  private static final Set<String> PASSING =
      Set.of("also", "let", "apply", "run", "forEach", "onEach", "map", "mapNotNull");
  private static final Set<String> COLLECTIONS =
      Set.of("listOf", "mutableListOf", "arrayListOf", "setOf", "mutableSetOf", "arrayOf");
  private static final Set<String> ADDING = Set.of("add", "addLast", "addFirst", "plusAssign");
  private static final Set<Object> STORING = Set.of(KtTokens.EQ, KtTokens.PLUSEQ);

  boolean outlives() {
    PsiElement value = collected();
    PsiElement parent = value.getParent();
    if (parent instanceof KtQualifiedExpression qualified
        && qualified.getReceiverExpression() == value) {
      return !isEndedOrPassedOn(qualified.getSelectorExpression());
    }
    if (parent instanceof KtValueArgument) {
      return !isHandledBy(callAround(parent));
    }
    if (parent instanceof KtProperty property) {
      return !isJoinedLater(property.getName());
    }
    return !(isStored(parent, value)
        && isJoinedLater(nameOf(Trees.selectedIn(((KtBinaryExpression) parent).getLeft()))));
  }

  private PsiElement collected() {
    PsiElement value = Trees.outermost(Invocations.withReceiver(launch));
    while (value.getParent() instanceof KtValueArgument argument
        && Invocations.calls(callAround(argument), COLLECTIONS)) {
      value = Trees.outermost(callAround(argument));
    }
    return value;
  }

  private static KtCallExpression callAround(PsiElement argument) {
    return PsiTreeUtil.getParentOfType(argument, KtCallExpression.class);
  }

  private boolean isEndedOrPassedOn(@Nullable KtExpression selector) {
    return selector instanceof KtCallExpression call
        && (Joins.isJoin(call) || Invocations.calls(call, PASSING));
  }

  private boolean isHandledBy(KtCallExpression call) {
    KtExpression list = Psi.receiverOf(call);
    return Invocations.calls(call, ALL)
        || list == null
        || !Invocations.calls(call, ADDING)
        || isJoinedLater(nameOf(Trees.selectedIn(list)));
  }

  private static boolean isStored(PsiElement parent, PsiElement value) {
    return parent instanceof KtBinaryExpression binary
        && binary.getRight() == value
        && STORING.contains(binary.getOperationToken());
  }

  private boolean isJoinedLater(@Nullable String holder) {
    if (holder == null) {
      return true;
    }
    Joins joins = new Joins(launch, block);
    Deque<PsiElement> open = new ArrayDeque<>(List.of(block.getBodyExpression()));
    while (!open.isEmpty()) {
      PsiElement element = open.pop();
      if (element instanceof KtCallExpression call && joins.ends(call, holder)) {
        return true;
      }
      if (!Trees.isBoundary(element)) {
        open.addAll(List.of(element.getChildren()));
      }
    }
    return false;
  }
}
