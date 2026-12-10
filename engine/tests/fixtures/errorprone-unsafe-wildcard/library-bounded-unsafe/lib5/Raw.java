package lib5;
public class Raw {
  public static <E extends Enum<E>> void take(Obs<? super E> o, E e) {}
  public static <E extends Enum<E>> Obs<? super E> give(E e) { return null; }
}
