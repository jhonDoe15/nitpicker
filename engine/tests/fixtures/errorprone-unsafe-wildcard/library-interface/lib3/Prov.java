package lib3;
public interface Prov<S extends Prov<S, C>, C extends Number> {
  C value();
  static <T extends Prov<? super T, C>, C extends Number> T get(Class<T> type) { return null; }
  static <U> Box<? super U> make(Box<? super U> b) { return b; }
  default <U> void put(Box<? super U> b) {}
  private <U> Box<? super U> hidden(Box<? super U> b) { return b; }
  private static <U> void hiddenStatic(Box<? super U> b) {}
}
