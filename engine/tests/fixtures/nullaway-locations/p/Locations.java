package p;

import java.io.Reader;
import java.util.List;
import java.util.function.Supplier;
import org.jspecify.annotations.NonNull;
import org.jspecify.annotations.Nullable;

@Nullable
class Locations<@Nullable T, @NonNull U extends Object, @Nullable V extends @Nullable Object> extends @Nullable Base implements @NonNull Marker {
  @Nullable int primitiveField;
  @Nullable int[] primitiveArray;
  int @Nullable [] annotatedPrimitiveArray;
  @Nullable String[] stringArray;
  String @Nullable [] stringArrayAnnotated;
  @Nullable Outer.Inner outerInner;
  Outer.@Nullable Inner innerAnnotated;
  @Nullable Outer.@NonNull Inner both;
  List<@Nullable Outer.Inner> outerInArgument;
  List<@Nullable ?> wildcard;
  List<@NonNull ? extends String> boundedWildcard;
  List<@Nullable ? super String> lowerWildcard;
  List<@Nullable @NonNull ?> twoOnWildcard;
  List<? extends @Nullable String> onBound;
  @Nullable Outer.Inner[] outerArray;

  @Nullable Locations() {}

  Locations(int x) {}

  @Nullable String method(@Nullable String p, @Nullable int q, @Nullable String... rest) throws @Nullable RuntimeException {
    @Nullable String local = (@Nullable String) p;
    @Nullable int localInt = 3;
    String @Nullable [] localArray = null;
    @Nullable Outer.Inner localOuter = null;
    Object cast = (List<@Nullable String>) (Object) null;
    Object cast2 = (List<@Nullable ?>) (Object) null;
    Object cast3 = (@Nullable int) 3;
    Object cast4 = (@Nullable String[]) null;
    Object cast5 = (@Nullable Outer.Inner) null;
    boolean test = p instanceof @Nullable String;
    boolean test2 = (Object) p instanceof List<@Nullable ?>;
    boolean test3 = (Object) p instanceof List<@Nullable ?> l;
    if (p instanceof @Nullable String s) {}
    Object made = new @Nullable Object();
    Object made2 = new java.util.ArrayList<@Nullable String>();
    Object arr = new String @Nullable [3];
    Object arr2 = new @Nullable String[3];
    Object arr3 = new String @Nullable [] {"x"};
    Object arr4 = new @Nullable int[2];
    Object arr5 = new String @Nullable [2] @NonNull [3];
    Supplier<Object> ref = @Nullable Object::new;
    try {
    } catch (@Nullable IllegalStateException | @NonNull IllegalArgumentException e) {
    }
    for (@Nullable String each : List.of("a")) {}
    try (@Nullable Reader reader = new java.io.StringReader("")) {
    } catch (java.io.IOException e) {
    }
    java.util.function.Function<String, String> f = (@Nullable String a) -> a;
    return local;
  }

  void receiver(@Nullable Locations<T, U, V> this) {}

  <@Nullable W extends @NonNull Object, @Nullable X extends Comparable<X> & Cloneable> void typeParams() {}

  <@Nullable Z extends java.util.List<String>> void qualifiedBound() {}

  <@Nullable Q extends Outer.@NonNull Inner> void occupiedBound() {}

  class Nested {}

  enum E {
    @Nullable A,
    B
  }

  @interface Ann {
    @Nullable String value();

    @Nullable int number();

    String @Nullable [] names();

    Class<@Nullable ?> type();
  }

  record R(@Nullable String a, @Nullable int b) {
    R {
    }
  }

  record S(@Nullable int c) {}
}

class Base {}

interface Marker {}

class Outer {
  class Inner {}
}
