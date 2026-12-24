package nitpicker.kotlinpsi.facts.locking;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.facts.names.LocalNames;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Assignments;
import nitpicker.kotlinpsi.facts.tree.Assignments.Target;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtOperationExpression;
import org.jetbrains.kotlin.psi.KtThisExpression;
import org.jetbrains.kotlin.psi.KtUnaryExpression;
import org.jetbrains.kotlin.psi.psiUtil.KtPsiUtilKt;

final class FieldWrites {
  private static final Set<String> EXPLICIT_LOCKS = Set.of("lock", "tryLock", "lockInterruptibly");

  private final FileContext context;
  private final List<Object> found = new ArrayList<>();

  FieldWrites(FileContext context) {
    this.context = context;
  }

  List<Object> found() {
    return found;
  }

  void assignment(KtBinaryExpression assignment, @Nullable Frame frame) {
    if (Assignments.isAssignment(assignment)) {
      add(assignment, Assignments.targetOf(assignment.getLeft()), frame);
    }
  }

  void step(KtUnaryExpression unary, @Nullable Frame frame) {
    if (Assignments.isStep(unary)) {
      add(unary, Assignments.targetOf(unary.getBaseExpression()), frame);
    }
  }

  private void add(KtOperationExpression write, @Nullable Target target, @Nullable Frame frame) {
    if (target == null || target.label() != null) {
      return;
    }
    List<Object> locals = LocalNames.of(Trees.bodyOwner(write));
    found.add(
        m(
            "line",
            context.startLine(write),
            "target",
            target.name(),
            "viaThis",
            target.viaThis(),
            "operator",
            write.getOperationReference().getText(),
            "readsTarget",
            readsTarget(write, target.name(), locals.contains(target.name())),
            "synchronizedFunction",
            LockedFunctions.isSynchronized(write),
            "explicitLock",
            takesLock(LockedFunctions.around(write)),
            "locals",
            locals,
            "scopes",
            Frames.scopes(frame)));
  }

  private static boolean readsTarget(PsiElement write, String name, boolean shadowed) {
    return !(write instanceof KtBinaryExpression assignment)
        || PsiTreeUtil.findChildrenOfType(assignment.getRight(), KtNameReferenceExpression.class)
            .stream()
            .filter(reference -> name.equals(reference.getReferencedName()))
            .anyMatch(reference -> readsProperty(reference, shadowed));
  }

  private static boolean readsProperty(KtNameReferenceExpression reference, boolean shadowed) {
    var qualified = KtPsiUtilKt.getQualifiedExpressionForSelector(reference);
    return qualified == null
        ? !shadowed
        : qualified.getReceiverExpression() instanceof KtThisExpression;
  }

  private static boolean takesLock(@Nullable KtDeclarationWithBody owner) {
    Collection<KtCallExpression> calls =
        PsiTreeUtil.findChildrenOfType(owner, KtCallExpression.class);
    return calls.stream().anyMatch(call -> Invocations.calls(call, EXPLICIT_LOCKS));
  }
}
