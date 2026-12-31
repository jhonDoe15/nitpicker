class Endless {
  interface N<Z> {}

  static class C implements N<N<? super C>> {}

  static class G<X> implements N<N<? super G<G<X>>>> {}

  void f(C c, G<String> g) {
    N<? super C> x = (N) c;
    N<? super G<String>> y = (N) g;
  }
}
