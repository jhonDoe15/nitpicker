package u; import w.*;
class U15<U> {
  void m() { Callable<Box<? super U>> c = () -> null; }
  interface Callable<V> { V call(); }
}
