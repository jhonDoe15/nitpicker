package u; import w.*;
class U16<U> {
  void m() { Callable<Box<? super U>> c = () -> { return null; }; }
  static class H<Q> { interface Callable<V> { V call(); } }
  interface Callable<V> extends H.Callable<V> { }
}
