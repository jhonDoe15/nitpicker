package nitpicker.kotlinpsi.bodies.reads;

import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtEscapeStringTemplateEntry;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtStringTemplateEntry;
import org.jetbrains.kotlin.psi.KtStringTemplateExpression;

final class Texts {
  private Texts() {}

  static @Nullable String of(@Nullable KtExpression expression) {
    if (!(expression instanceof KtStringTemplateExpression template)
        || template.hasInterpolation()) {
      return null;
    }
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
