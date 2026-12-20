package fx;

import java.util.List;
import java.util.Map;

public class Nested<K extends java.io.Closeable> {
  public class Part<V extends java.net.URL> { V v; }
  Nested<java.io.Reader>.Part<java.net.URL> field;
  Map<K, ? extends java.nio.file.Path> wild;
  List<? super java.sql.Timestamp>[] arrays;
  @java.lang.annotation.Documented @interface Hidden { }
  @Hidden java.util.Date marked;
  @Deprecated(since = "1") void declared(@Hidden java.util.Locale l) { }
  <S extends java.net.Socket & java.lang.Cloneable, R extends java.util.Currency> R pick(List<S> sockets) { return null; }
  static abstract class Base<T extends java.util.TimeZone> { abstract T get(); }
  static <E extends Enum<E>> E first(Class<E> type, Object... rest) throws java.rmi.RemoteException { return null; }
  Object classValue() { return java.util.concurrent.TimeUnit[].class; }
  interface Op { java.util.OptionalInt run(java.util.BitSet bits); }
  Op op = bits -> java.util.OptionalInt.of(bits.length());
}
