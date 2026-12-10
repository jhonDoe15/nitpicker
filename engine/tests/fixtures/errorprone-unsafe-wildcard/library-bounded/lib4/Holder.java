package lib4;
public class Holder<D extends Enum<D>> implements Stat<D> {
  public Obs<? super D> field;
  public static <E extends Enum<E>> Obs<? super E> of(E e) { return null; }
  public <E extends Enum<E>> void with(Obs<? super E> o, E e) {}
  public static <E extends Enum<E>> Holder<E> holder() { return new Holder<>(); }
  public void add(Obs<? super D> o) {}
  public Obs<? super D> get() { return null; }
  public java.util.List<Obs<? super D>> all() { return null; }
  public void put(Obs<? super D> o) {}
  public Obs<? super D> take() { return null; }
  public class Inner { public Obs<? super D> inner; }
}
