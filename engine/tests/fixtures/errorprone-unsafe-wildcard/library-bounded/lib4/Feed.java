package lib4;
public class Feed {
  public static <X extends Derived<X>> void feed(Gen<? super X> g, X x) {}
}
