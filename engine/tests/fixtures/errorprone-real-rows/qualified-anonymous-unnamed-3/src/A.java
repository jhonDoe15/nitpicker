public class A {
  static class Mid { class In { } }
  static class Sub extends Mid { void f(Sub s) { Object o = s.new In() {}; } }
  static class G<T> { class In3 { } }
  static class H extends G<String> { void f(H h) { Object o = h.new In3() {}; } }
}
