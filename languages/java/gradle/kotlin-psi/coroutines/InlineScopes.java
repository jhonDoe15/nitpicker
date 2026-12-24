package nitpicker.kotlinpsi.coroutines;

import static nitpicker.kotlinpsi.syntax.Psi.isNamed;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Shapes.calledName;
import static nitpicker.kotlinpsi.syntax.Shapes.nameOrCallee;

import java.util.Set;
import nitpicker.kotlinpsi.coroutines.Contexts.Kind;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtPsiUtil;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;

final class InlineScopes {
  private static final Set<String> INLINE_OPERATORS =
      Set.of(
          "map",
          "mapNotNull",
          "mapIndexed",
          "mapIndexedNotNull",
          "flatMap",
          "filter",
          "filterNot",
          "filterIndexed",
          "onEach",
          "associate",
          "associateBy",
          "associateWith",
          "groupBy",
          "partition",
          "fold",
          "reduce",
          "sumOf",
          "any",
          "all",
          "none",
          "count",
          "first",
          "firstOrNull",
          "last",
          "lastOrNull",
          "find",
          "single",
          "singleOrNull",
          "sortedBy",
          "sortedByDescending",
          "maxByOrNull",
          "minByOrNull",
          "maxOf",
          "minOf",
          "takeWhile",
          "dropWhile",
          "distinctBy",
          "mapTo",
          "filterTo",
          "flatMapTo",
          "forEachIndexed");
  private static final Set<String> COLLECTION_RESULTS =
      Set.of(
          "toList",
          "toMutableList",
          "toSet",
          "toMutableSet",
          "sorted",
          "sortedDescending",
          "distinct",
          "reversed",
          "asSequence",
          "asIterable",
          "keys",
          "values",
          "entries",
          "indices",
          "filterNotNull");
  private static final Set<String> FACTORIES =
      Set.of(
          "listOf",
          "mutableListOf",
          "arrayListOf",
          "setOf",
          "mutableSetOf",
          "hashSetOf",
          "linkedSetOf",
          "mapOf",
          "mutableMapOf",
          "hashMapOf",
          "linkedMapOf",
          "arrayOf",
          "intArrayOf",
          "sequenceOf",
          "emptyList",
          "emptySet",
          "emptyMap",
          "listOfNotNull",
          "buildList",
          "buildSet",
          "buildMap",
          "List",
          "Array");
  private static final Set<String> TYPES =
      Set.of(
          "List",
          "MutableList",
          "ArrayList",
          "Set",
          "MutableSet",
          "HashSet",
          "LinkedHashSet",
          "Collection",
          "MutableCollection",
          "Iterable",
          "Sequence",
          "Map",
          "MutableMap",
          "HashMap",
          "LinkedHashMap",
          "Array",
          "IntArray",
          "LongArray",
          "ByteArray",
          "CharArray",
          "DoubleArray",
          "FloatArray",
          "ShortArray",
          "BooleanArray",
          "IntRange",
          "LongRange",
          "CharRange");
  private static final Set<String> CONTAINERS =
      Set.of(
          "List",
          "MutableList",
          "ArrayList",
          "Set",
          "MutableSet",
          "HashSet",
          "LinkedHashSet",
          "Collection",
          "MutableCollection",
          "Iterable",
          "Sequence",
          "Array");
  private static final Set<String> INDEXED =
      Set.of(
          "mapIndexed",
          "mapIndexedNotNull",
          "filterIndexed",
          "forEachIndexed",
          "fold",
          "reduce",
          "mapTo",
          "filterTo",
          "flatMapTo");
  private static final Set<String> RANGE_OPERATORS = Set.of("..", "..<", "until", "downTo", "step");
  private static final int DEPTH = 6;

  private InlineScopes() {}

  static boolean isInlineOperator(String name, @Nullable KtExpression receiver) {
    return INLINE_OPERATORS.contains(name) && receiver != null && isCollection(receiver);
  }

  private static boolean isCollection(KtExpression expression) {
    KtExpression target = KtPsiUtil.safeDeparenthesize(expression);
    for (int depth = 0; depth <= DEPTH; depth++) {
      if (!(target instanceof KtQualifiedExpression qualified && keepsCollection(qualified))) {
        return createsCollection(target);
      }
      target = KtPsiUtil.safeDeparenthesize(qualified.getReceiverExpression());
    }
    return false;
  }

  private static boolean keepsCollection(KtQualifiedExpression qualified) {
    String name = nameOrCallee(qualified.getSelectorExpression());
    return name != null && (INLINE_OPERATORS.contains(name) || COLLECTION_RESULTS.contains(name));
  }

  private static boolean createsCollection(KtExpression target) {
    if (target instanceof KtCallExpression call && isNamed(call.getCalleeExpression(), FACTORIES)) {
      return true;
    }
    if (target instanceof KtBinaryExpression binary) {
      return isRange(binary);
    }
    String type = ReceiverTypes.simpleOf(target);
    return type != null && TYPES.contains(type);
  }

  static boolean isRange(KtBinaryExpression binary) {
    return isNamed(binary.getOperationReference(), RANGE_OPERATORS);
  }

  static boolean passesElement(@Nullable PsiElement callee) {
    return "forEach".equals(nameOf(callee))
        || (isNamed(callee, INLINE_OPERATORS) && !isNamed(callee, INDEXED));
  }

  static @Nullable String elementType(String text) {
    String compact = text.replaceAll("\\s+", "").replace("?", "");
    int open = compact.indexOf('<');
    if (open < 0 || !compact.endsWith(">") || !CONTAINERS.contains(compact.substring(0, open))) {
      return null;
    }
    String inner = compact.substring(open + 1, compact.length() - 1);
    if (hasTopLevelComma(inner)) {
      return null;
    }
    String element = inner.replaceFirst("^(?:out|in)(?=[A-Z])", "");
    int arguments = element.indexOf('<');
    return arguments < 0 ? element : element.substring(0, arguments);
  }

  private static boolean hasTopLevelComma(String arguments) {
    int depth = 0;
    for (int i = 0; i < arguments.length(); i++) {
      char character = arguments.charAt(i);
      if (character == '<') {
        depth++;
      } else if (character == '>') {
        depth--;
      } else if (character == ',' && depth == 0) {
        return true;
      }
    }
    return false;
  }

  static boolean flowsOnOffloaded(KtCallExpression builder) {
    PsiElement current = builder;
    while (current.getParent() instanceof KtQualifiedExpression chain) {
      Kind kind = flowOnKind(chain);
      if (kind != Kind.NONE) {
        return kind == Kind.OFFLOADED;
      }
      current = chain;
    }
    return false;
  }

  private static Kind flowOnKind(KtQualifiedExpression chain) {
    return chain.getSelectorExpression() instanceof KtCallExpression call
            && "flowOn".equals(calledName(call))
        ? Contexts.of(CoroutineScopes.contextArgument(call))
        : Kind.NONE;
  }
}
