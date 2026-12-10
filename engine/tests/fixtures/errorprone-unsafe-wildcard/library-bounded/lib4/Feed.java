package lib4;
public class Feed {
  public static <X extends Derived<X>> void feed(Gen<? super X> g, X x) {}
  public static <E extends Enum<E>> void obs(Obs<? super E> o, E e) {}
  public static <E extends Enum<E>> Make<E> maker() { return null; }
}
