package lib6;
public interface Prov<S extends Prov<S, C>, C extends Number> {
  static <T extends Prov<? super T, C>, C extends Number> T get(Class<T> type) { return null; }
  static <T extends Prov<? super T, C>, C extends Number> T any() { return null; }
}
