package nitpicker.kotlinpsi.load;

import static nitpicker.kotlinpsi.syntax.Psi.nameOf;

import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.KtNodeTypes;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtConstantExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtStringTemplateExpression;

record LiteralType(Set<String> accepting) {
  private static final String COMPARABLE = "Comparable";
  private static final LiteralType INTEGER =
      new LiteralType(Set.of("Int", "Long", "Short", "Byte", "Number", COMPARABLE));
  private static final LiteralType LONG = new LiteralType(Set.of("Long", "Number", COMPARABLE));
  private static final LiteralType DOUBLE =
      new LiteralType(Set.of("Double", "Float", "Number", COMPARABLE));
  private static final LiteralType BOOLEAN = new LiteralType(Set.of("Boolean", COMPARABLE));
  private static final LiteralType STRING =
      new LiteralType(Set.of("String", "CharSequence", COMPARABLE));
  private static final LiteralType MAP = new LiteralType(Set.of("Map"));
  private static final LiteralType MUTABLE_MAP = new LiteralType(Set.of("MutableMap", "Map"));
  private static final LiteralType LIST = new LiteralType(Set.of("List", "Collection", "Iterable"));
  private static final LiteralType MUTABLE_LIST =
      new LiteralType(Set.of("MutableList", "List", "MutableCollection", "Collection", "Iterable"));
  private static final LiteralType SET = new LiteralType(Set.of("Set", "Collection", "Iterable"));

  private static final Map<String, LiteralType> FACTORIES =
      Map.of(
          "emptyMap",
          MAP,
          "mapOf",
          MAP,
          "mutableMapOf",
          MUTABLE_MAP,
          "hashMapOf",
          MUTABLE_MAP,
          "emptyList",
          LIST,
          "listOf",
          LIST,
          "mutableListOf",
          MUTABLE_LIST,
          "arrayListOf",
          MUTABLE_LIST,
          "emptySet",
          SET,
          "setOf",
          SET);

  boolean fits(String parameterType) {
    return "Any".equals(parameterType) || accepting.contains(parameterType);
  }

  static @Nullable LiteralType of(@Nullable KtExpression expression) {
    KtExpression value = KtPsiUtil.safeDeparenthesize(expression);
    if (value instanceof KtStringTemplateExpression) {
      return STRING;
    }
    if (value instanceof KtConstantExpression constant) {
      return ofConstant(constant);
    }
    String factory =
        value instanceof KtCallExpression call ? nameOf(call.getCalleeExpression()) : null;
    return factory == null ? null : FACTORIES.get(factory);
  }

  private static @Nullable LiteralType ofConstant(KtConstantExpression constant) {
    var kind = constant.getNode().getElementType();
    if (kind == KtNodeTypes.INTEGER_CONSTANT) {
      return constant.getText().endsWith("L") ? LONG : INTEGER;
    }
    if (kind == KtNodeTypes.FLOAT_CONSTANT) {
      return DOUBLE;
    }
    return kind == KtNodeTypes.BOOLEAN_CONSTANT ? BOOLEAN : null;
  }
}
