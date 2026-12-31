import java.util.*; import java.util.function.*; import java.util.stream.*;
class A {
  static <T> List<T> wrap(T t){return null;}
  static <T> void take(List<T> t){}
  static <T> T of(Supplier<T> s){return null;}
  static List<String> raw(List r){return null;}
  void m(List raw, List<String> ls, Map rm) {
    List<String> a = of(() -> raw);
    Object c = wrap(of(() -> raw)).get(0).size();
    Object d = wrap(wrap(raw)).get(0).get(0).size();
    Object e = wrap(raw(raw)).get(0).get(0).length();
    int f = wrap(new ArrayList<String>(raw)).get(0).get(0).length();
  }
}
