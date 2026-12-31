import java.util.*; import java.util.function.*; import java.util.stream.*;
class A {
  static <T> T id(T t){return t;}
  static <T> List<T> wrap(T t){return null;}
  void m(List raw) {
    List<String> a = wrap(id(raw));
  }
}
