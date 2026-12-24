package nitpicker.kotlinpsi.facts.declare.signature;

import static nitpicker.kotlinpsi.syntax.Psi.annotationEntries;
import static nitpicker.kotlinpsi.syntax.Psi.annotationNames;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtParameter;

public final class Parameters {
  private final FileContext context;

  public Parameters(FileContext context) {
    this.context = context;
  }

  public List<Object> describe(List<KtParameter> declared) {
    List<Object> parameters = new ArrayList<>();
    for (KtParameter parameter : declared) {
      parameters.add(describe(parameter));
    }
    return parameters;
  }

  private Map<String, Object> describe(KtParameter parameter) {
    return m(
        "name",
        parameter.getName(),
        "type",
        clip(parameter.getTypeReference()),
        "vararg",
        parameter.isVarArg(),
        "default",
        parameter.hasDefaultValue(),
        "defaultValue",
        clip(parameter.getDefaultValue()),
        "property",
        propertyKind(parameter),
        "visibility",
        parameter.hasValOrVar() ? Visibility.ofMember(parameter) : null,
        "line",
        context.nameLine(parameter),
        "annotations",
        annotationNames(parameter),
        "inlining",
        inlining(parameter),
        "annotationEntries",
        annotationEntries(parameter));
  }

  private static @Nullable String propertyKind(KtParameter parameter) {
    if (!parameter.hasValOrVar()) {
      return null;
    }
    return parameter.isMutable() ? "var" : "val";
  }

  private static @Nullable String inlining(KtParameter parameter) {
    if (parameter.hasModifier(KtTokens.CROSSINLINE_KEYWORD)) {
      return "crossinline";
    }
    return parameter.hasModifier(KtTokens.NOINLINE_KEYWORD) ? "noinline" : null;
  }
}
