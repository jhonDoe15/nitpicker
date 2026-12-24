package nitpicker.kotlinpsi.facts.updates;

import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.List;
import nitpicker.kotlinpsi.facts.names.LocalNames;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Assignments;
import nitpicker.kotlinpsi.facts.tree.Assignments.Target;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.facts.tree.Trees;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBinaryExpression;

public final class Updates {
  private final FileContext context;
  private final Collected collected;

  public Updates(FileContext context, Collected collected) {
    this.context = context;
    this.collected = collected;
  }

  public void assignment(KtBinaryExpression assignment, @Nullable Frame frame) {
    if (!Assignments.isAssignment(assignment)) {
      return;
    }
    Target target = Assignments.targetOf(assignment.getLeft());
    PsiElement scope = Trees.bodyOwner(assignment);
    List<Object> properties = LocalNames.properties(scope);
    ValueScan value = ValueScan.of(assignment.getRight());
    boolean readsLocal = value.readsAnyOf(properties);
    if (target == null || !(value.hasCalls() || readsLocal)) {
      return;
    }
    collected.add(
        Kind.UPDATES,
        m(
            "line",
            context.nameLine(assignment),
            "operator",
            assignment.getOperationReference().getText(),
            "target",
            target.name(),
            "viaThis",
            target.viaThis(),
            "value",
            value.items(),
            "branching",
            value.isBranching(),
            "locals",
            LocalNames.of(scope),
            "properties",
            properties,
            "scopes",
            Frames.scopes(frame),
            "steps",
            readsLocal && !properties.contains(target.name()) ? Steps.before(assignment) : null));
  }
}
