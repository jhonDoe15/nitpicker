package nitpicker.kotlinpsi.mutation;

import static nitpicker.kotlinpsi.syntax.Psi.annotationNames;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Pattern;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtAnnotationEntry;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFunctionType;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtTypeReference;

final class Functions {
  private static final String UNIT = "Unit";
  private static final Pattern IS_FORM = Pattern.compile("is[A-Z_].*");

  final List<Object> entries = new ArrayList<>();
  private final Spans spans;
  private final Set<String> projectInline;

  Functions(Spans spans, Set<String> projectInline) {
    this.spans = spans;
    this.projectInline = projectInline;
  }

  static boolean takesUnitLambda(KtNamedFunction function) {
    List<KtFunctionType> lambdas =
        function.getValueParameters().stream()
            .map(KtParameter::getTypeReference)
            .filter(type -> type != null && type.getTypeElement() instanceof KtFunctionType)
            .map(type -> (KtFunctionType) type.getTypeElement())
            .toList();
    return !lambdas.isEmpty()
        && lambdas.stream().allMatch(type -> UNIT.equals(type.getReturnTypeReference().getText()));
  }

  void declare(KtNamedFunction function, String owner, @Nullable String staticOwner) {
    if (!function.hasBody()) {
      return;
    }
    boolean jvmStatic = annotationNames(function).contains("JvmStatic");
    entries.add(
        m(
            "name", function.getName(),
            "jvmName", jvmName(function),
            "class", owner,
            "start", spans.firstLine(function),
            "end", spans.lastLine(function),
            "suspend", function.hasModifier(KtTokens.SUSPEND_KEYWORD),
            "inline", function.hasModifier(KtTokens.INLINE_KEYWORD),
            "returnsUnit", returnsUnit(function),
            "inlineCalls", inlineCalls(function),
            "staticIn", jvmStatic ? staticOwner : null));
  }

  void declareAccessors(KtProperty property, String owner) {
    String name = property.getName();
    boolean isForm = IS_FORM.matcher(name).matches();
    if (isInlined(property, property.getGetter())) {
      String getter = isForm ? name : "get" + capitalized(name);
      entries.add(accessor(property.getGetter(), getter, owner));
    }
    if (isInlined(property, property.getSetter())) {
      String setter = "set" + (isForm ? name.substring(2) : capitalized(name));
      entries.add(accessor(property.getSetter(), setter, owner));
    }
  }

  private static boolean isInlined(KtProperty property, @Nullable KtPropertyAccessor accessor) {
    return accessor != null
        && accessor.hasBody()
        && (property.hasModifier(KtTokens.INLINE_KEYWORD)
            || accessor.hasModifier(KtTokens.INLINE_KEYWORD));
  }

  private Map<String, Object> accessor(KtPropertyAccessor accessor, String name, String owner) {
    return m(
        "name",
        name,
        "class",
        owner,
        "start",
        spans.firstLine(accessor),
        "end",
        spans.lastLine(accessor),
        "suspend",
        false,
        "inline",
        true,
        "returnsUnit",
        false,
        "inlineCalls",
        List.of());
  }

  private static String capitalized(String name) {
    return Character.toUpperCase(name.charAt(0)) + name.substring(1);
  }

  private static @Nullable String jvmName(KtNamedFunction function) {
    for (KtAnnotationEntry entry : function.getAnnotationEntries()) {
      if ("JvmName".equals(entry.getShortName().asString())
          && !entry.getValueArguments().isEmpty()) {
        KtExpression value = entry.getValueArguments().get(0).getArgumentExpression();
        return value.getText().replace("\"", "");
      }
    }
    return null;
  }

  private static boolean returnsUnit(KtNamedFunction function) {
    KtTypeReference type = function.getTypeReference();
    return type == null ? function.hasBlockBody() : UNIT.equals(type.getText());
  }

  private List<String> inlineCalls(KtNamedFunction function) {
    Set<String> names = new TreeSet<>();
    for (KtCallExpression call : PsiTreeUtil.findChildrenOfType(function, KtCallExpression.class)) {
      KtExpression callee = call.getCalleeExpression();
      if (projectInline.contains(callee.getText())) {
        names.add(callee.getText());
      }
    }
    return new ArrayList<>(names);
  }
}
