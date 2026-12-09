package q;

import java.util.List;
import java.util.Map;
import java.util.function.Function;
import org.jspecify.annotations.*;

public class Edges<T> implements Comparable<@Nullable Edges<T>>, @Nullable Face {

  class Inner {
    class Innermost {}

    void receiver(Edges<T>.@Nullable Inner this) {}

    Inner(@Nullable Edges<T> Edges.this) {}
  }

  static class Gen<X> {
    class In {}
  }

  @org.jspecify.annotations.Nullable String fq;
  @Nullable Edges<T>.Inner genericOuter;
  List<Edges<T>.@Nullable Inner> innerArg;
  @Nullable Edges.Inner.Innermost leading;
  @Nullable @NonNull Edges.Inner twoLeading;
  List<@Nullable ? extends String[]> arrayBound;
  List<@Nullable ? extends String @NonNull []> annotatedArrayBound;
  List<@Nullable ? extends Edges<T>.Inner> qualifiedBound;
  List<@Nullable ? extends Edges<T>.@NonNull Inner> occupiedBound;
  List<@Nullable ? extends @NonNull String> occupiedSimple;
  Map<@Nullable ?, List<@NonNull ?>> two;
  @SuppressWarnings("JSpecifyUnrecognizedAnnotationLocation") @Nullable int suppressed;
  @Deprecated @Nullable int afterOther;
  final @Nullable int afterFinal;
  @Nullable int a, b;

  @Nullable Edges() {
    afterFinal = 0;
  }

  public int compareTo(@Nullable Edges<T> other) {
    return 0;
  }

  <@Nullable S extends @Nullable Object> void bounded() {}

  <@Nullable S extends List<String>> void generic() {}

  public <S> @Nullable S afterTypeParams() {
    return null;
  }

  public <S> @Nullable int afterTypeParamsPrimitive() {
    return 0;
  }

  void m(Object o, Edges<T> e) throws @Nullable Exception {
    Object x = (@Nullable Edges<T>.Inner[]) o;
    Object y = (@Nullable List<String>) o;
    Object z = (@Nullable Comparable<String> & java.io.Serializable) o;
    Object w = (Comparable<String> & java.io.@Nullable Serializable) o;
    Object v = new @Nullable Edges<String>();
    Object u = e.new @Nullable Inner();
    Object t = new Edges<String>() {};
    Object s = new @Nullable Face() {};
    Object r = new Edges.@Nullable Inner[0];
    Object q = new @Nullable Edges.Inner[0];
    Object p = new int @Nullable [0];
    Function<Object, String> f = @Nullable String::valueOf;
    Function<Object, String> g = String::<@Nullable Object>valueOf;
    boolean n = o instanceof @Nullable Edges.Inner;
    boolean k = o instanceof @Nullable String @NonNull [];
    if (o instanceof final @Nullable Edges.Inner in) {}
    if (o instanceof @Nullable String[] arr) {}
    var list = List.<@Nullable String>of();
    @Nullable String[] locals = null;
    @Nullable Edges.Inner[] localOuter = null;
    String @Nullable [] @NonNull [] twoDims = null;
    Runnable run = () -> {
      @Nullable String inLambda = null;
    };
    class Local {
      @Nullable String field;
    }
    try {
      throw new Exception();
    } catch (final @Nullable Exception ex) {
    }
  }

  void params(@Nullable String... rest) {}

  void params2(@Nullable int... rest) {}

  void params3(@Nullable Edges.Inner... rest) {}

  void params4(String @Nullable ... rest) {}


  sealed interface Shape permits Circle {}

  record Circle(@Nullable int r) implements Shape {}

  enum Kind implements @Nullable Face {
    @Nullable @NonNull ONE,
    @Deprecated
    @Nullable
    TWO;
  }

  @interface Marker {
    @Nullable int[] values();

    Class<? extends @Nullable Object> type();
  }
}

interface Face {}
