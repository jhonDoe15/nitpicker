package nitpicker.kotlinpsi.design.declare;

import java.util.Set;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.model.Source;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtTypeReference;

public final class Mutables {
  private static final int HOPS = 4;
  private static final Set<String> CREATORS =
      Set.of(
          "mutableListOf",
          "mutableMapOf",
          "mutableSetOf",
          "arrayListOf",
          "hashMapOf",
          "hashSetOf",
          "linkedMapOf",
          "linkedSetOf",
          "sortedMapOf",
          "sortedSetOf",
          "ArrayList",
          "HashMap",
          "HashSet",
          "LinkedHashMap",
          "LinkedHashSet",
          "LinkedList",
          "TreeMap",
          "TreeSet",
          "ArrayDeque",
          "PriorityQueue",
          "ConcurrentHashMap",
          "CopyOnWriteArrayList",
          "StringBuilder",
          "StringBuffer",
          "arrayOf",
          "intArrayOf",
          "longArrayOf",
          "doubleArrayOf",
          "booleanArrayOf",
          "charArrayOf",
          "byteArrayOf",
          "shortArrayOf",
          "floatArrayOf",
          "IntArray",
          "LongArray",
          "DoubleArray",
          "BooleanArray",
          "CharArray",
          "ByteArray",
          "ShortArray",
          "FloatArray",
          "Array",
          "arrayOfNulls",
          "toMutableList",
          "toMutableSet",
          "toMutableMap");
  private static final Set<String> KEEPS_RECEIVER = Set.of("apply", "also");
  private static final Set<String> RETURNS_LAMBDA = Set.of("run", "let");
  private static final Set<String> READ_ONLY =
      Set.of("List", "Set", "Map", "Collection", "Iterable", "Sequence", "String", "CharSequence");

  private Mutables() {}

  public static boolean created(Prop prop) {
    KtExpression delegate = prop.delegate();
    return delegate == null
        ? created(prop.owner.source, prop.init)
        : lazyCreated(prop.owner.source, delegate);
  }

  public static boolean created(Source source, @Nullable KtExpression initializer) {
    KtExpression expression = Ps.parens(initializer);
    for (int hop = 0; hop < HOPS; hop++) {
      KtCallExpression call = callOf(expression);
      if (call == null) {
        return false;
      }
      String name = canonical(source, call);
      if (CREATORS.contains(name)) {
        return true;
      }
      expression = Ps.parens(next(call, name));
    }
    return false;
  }

  private static boolean lazyCreated(Source source, KtExpression delegate) {
    return Ps.parens(delegate) instanceof KtCallExpression call
        && "lazy".equals(Ps.name(call))
        && created(source, Ps.lambdaResult(call));
  }

  public static boolean readOnlyType(@Nullable KtTypeReference declared) {
    String text = Ps.typeText(declared, "").replace("?", "");
    return READ_ONLY.contains(text.substring(text.lastIndexOf('.') + 1));
  }

  private static @Nullable KtCallExpression callOf(@Nullable KtExpression expression) {
    KtExpression selector =
        expression instanceof KtQualifiedExpression qualified
            ? qualified.getSelectorExpression()
            : expression;
    return selector instanceof KtCallExpression call ? call : null;
  }

  private static String canonical(Source source, KtCallExpression call) {
    String name = Ps.name(call);
    if (name == null) {
      return "";
    }
    String imported = source.imports.getOrDefault(name, name);
    return imported.substring(imported.lastIndexOf('.') + 1);
  }

  private static @Nullable KtExpression next(KtCallExpression call, String name) {
    KtExpression receiver = Ps.receiverOf(call);
    if (KEEPS_RECEIVER.contains(name) && receiver != null) {
      return receiver;
    }
    return RETURNS_LAMBDA.contains(name) ? Ps.lambdaResult(call) : null;
  }
}
