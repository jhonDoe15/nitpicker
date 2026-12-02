package p;
public class V {
  static class Base { Base(String s, int... xs) {} }
  static class Gen<T> { Gen(T... items) {} }
  static class Pick { Pick(Object o) {} Pick(String s, Object... rest) {} }
  void m() {
    Object a = new Base("a", 1, 2) { };
    Object b = new Base("a") { };
    Object c = new Base("a", new int[] {1}) { };
    Object d = new Gen<String>("x", "y") { };
    Object e = new Pick("x", 1, 2) { };
    Object f = new Pick("x") { };
  }
}
