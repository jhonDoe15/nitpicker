package nitpicker.kotlinpsi.facts;

import java.util.Map;
import nitpicker.kotlinpsi.facts.predicates.Predicates;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.load.LoadCalls;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtWhenExpression;

final class ProductionFacts {
  private final LoadCalls loads;
  private final Predicates predicates;

  static @Nullable ProductionFacts of(FileContext context, Collected collected) {
    return context.isTest() ? null : new ProductionFacts(context, collected);
  }

  private ProductionFacts(FileContext context, Collected collected) {
    this.loads = new LoadCalls(context.file(), context::lineOf);
    this.predicates = new Predicates(context, collected);
  }

  void observe(PsiElement element, @Nullable Frame frame) {
    loads.observe(element);
    if (element instanceof KtBinaryExpression binary) {
      predicates.binary(binary, frame);
    } else if (element instanceof KtDotQualifiedExpression dotted) {
      predicates.containsForm(dotted, frame);
    } else if (element instanceof KtWhenExpression choice) {
      predicates.when(choice, frame);
    }
  }

  Map<String, Object> result() {
    return loads.result();
  }
}
