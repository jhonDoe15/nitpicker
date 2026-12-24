package nitpicker.kotlinpsi.design.judge;

import static nitpicker.kotlinpsi.syntax.Psi.isNamed;

import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.design.judge.Comparisons.Subject;
import nitpicker.kotlinpsi.design.lookup.Binding;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.KtNodeTypes;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtConstantExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtEscapeStringTemplateEntry;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLiteralStringTemplateEntry;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtPrefixExpression;
import org.jetbrains.kotlin.psi.KtStringTemplateEntry;
import org.jetbrains.kotlin.psi.KtStringTemplateExpression;
import org.jetbrains.kotlin.psi.ValueArgument;

final class Constants {
  private static final Set<String> COLLECTIONS =
      Set.of(
          "setOf",
          "listOf",
          "arrayOf",
          "hashSetOf",
          "linkedSetOf",
          "mutableSetOf",
          "mutableListOf");

  private final Ctx ctx;

  Constants(Ctx ctx) {
    this.ctx = ctx;
  }

  @Nullable
  List<String> all(@Nullable KtExpression expression, @Nullable Subject subject) {
    return Ps.parens(expression) instanceof KtCallExpression call
            && isNamed(call.getCalleeExpression(), COLLECTIONS)
        ? arguments(call, subject)
        : null;
  }

  private @Nullable List<String> arguments(KtCallExpression call, @Nullable Subject subject) {
    List<String> constants = new ArrayList<>();
    for (ValueArgument argument : call.getValueArguments()) {
      String constant = of(argument.getArgumentExpression(), subject);
      if (constant == null) {
        return null;
      }
      constants.add(constant);
    }
    return constants.isEmpty() ? null : constants;
  }

  @Nullable
  String of(@Nullable KtExpression expression, @Nullable Subject subject) {
    KtExpression e = Ps.parens(expression);
    if (e instanceof KtConstantExpression constant) {
      return literal(constant);
    }
    if (e instanceof KtPrefixExpression prefix) {
      return negative(prefix);
    }
    if (e instanceof KtStringTemplateExpression template) {
      return string(template);
    }
    if (e instanceof KtNameReferenceExpression name) {
      return named(name, subject);
    }
    return e instanceof KtDotQualifiedExpression dot ? qualified(dot, subject) : null;
  }

  private static @Nullable String negative(KtPrefixExpression prefix) {
    if (prefix.getOperationToken() != KtTokens.MINUS
        || !(Ps.parens(prefix.getBaseExpression()) instanceof KtConstantExpression constant)) {
      return null;
    }
    String positive = literal(constant);
    return positive == null ? null : "-" + positive;
  }

  private static @Nullable String literal(KtConstantExpression e) {
    Object type = e.getNode().getElementType();
    if (type == KtNodeTypes.NULL) {
      return null;
    }
    String text = e.getText().replace("_", "");
    return type == KtNodeTypes.CHARACTER_CONSTANT ? text.substring(1, text.length() - 1) : text;
  }

  private static @Nullable String string(KtStringTemplateExpression e) {
    StringBuilder out = new StringBuilder();
    for (KtStringTemplateEntry entry : e.getEntries()) {
      if (entry instanceof KtLiteralStringTemplateEntry) {
        out.append(entry.getText());
      } else if (entry instanceof KtEscapeStringTemplateEntry escape) {
        out.append(escape.getUnescapedValue());
      } else {
        return null;
      }
    }
    return out.toString();
  }

  private @Nullable String named(KtNameReferenceExpression reference, @Nullable Subject subject) {
    String name = reference.getReferencedName();
    Owner expected = subject == null ? null : subject.enumOwner();
    if (expected != null && expected.cases.contains(name)) {
      return name;
    }
    Owner sealed =
        ctx.bindings.bind(reference) instanceof Binding.Type type ? type.owner().caseOf() : null;
    return sealed != null && (subject == null || expected == sealed) ? name : null;
  }

  private @Nullable String qualified(KtDotQualifiedExpression dot, @Nullable Subject subject) {
    Owner owner = ctx.bindings.staticOwner(dot.getReceiverExpression());
    if (owner == null
        || !(dot.getSelectorExpression() instanceof KtNameReferenceExpression entry)) {
      return null;
    }
    Owner expected = subject == null ? null : subject.enumOwner();
    boolean fits = expected == null || expected == owner;
    String name = entry.getReferencedName();
    return fits && owner.cases.contains(name) ? name : null;
  }
}
