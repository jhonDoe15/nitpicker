import java.util.*; import java.util.function.*; import java.util.stream.*;
class A {
  static <T> T id(T t){return t;}
  static <T> List<T> wrap(T t){return null;}
  void m(List<? extends Number> l) {
    Object a = wrap(l.get(0)).stream().map(x -> (Number) x).count();
    Object h = Optional.ofNullable(l.get(0)).map(x -> (Number) x);
  }
}
