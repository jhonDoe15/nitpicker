package nitpicker.kotlinpsi.bodies.reads;

import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtEscapeStringTemplateEntry;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtStringTemplateEntry;
import org.jetbrains.kotlin.psi.KtStringTemplateExpression;

public final class Texts {
  private Texts() {}

  public static boolean isLiteral(@Nullable KtExpression expression) {
    return expression instanceof KtStringTemplateExpression template
        && !template.hasInterpolation();
  }

  static String of(KtStringTemplateExpression template) {
    StringBuilder text = new StringBuilder();
    for (KtStringTemplateEntry entry : template.getEntries()) {
      text.append(of(entry));
    }
    return text.toString();
  }

  static String of(KtStringTemplateEntry entry) {
    return entry instanceof KtEscapeStringTemplateEntry escape
        ? escape.getUnescapedValue()
        : entry.getText();
  }
}
