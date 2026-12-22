package fx;
import java.util.*;
import java.util.function.*;
import java.lang.annotation.*;
@Retention(RetentionPolicy.RUNTIME) @interface Mark { Class<?> value(); }
@Mark(java.io.File.class)
public class Shapes<T extends Number> extends ArrayList<T> implements Comparable<Shapes<T>>, java.io.Serializable {
  java.util.concurrent.atomic.AtomicLong f;
  Map<String, List<java.net.URI>> g;
  int[][] arr; java.sql.Date[] dates;
  public int compareTo(Shapes<T> o) { return 0; }
  @Deprecated public <X extends java.io.Reader> void m(X x, java.util.regex.Pattern p) throws java.io.IOException, java.text.ParseException {
    Object o = x; if (o instanceof java.nio.file.Path) {}
    Class<?> c = java.util.logging.Logger.class;
    Supplier<java.time.Instant> s = java.time.Instant::now;
    Runnable r = () -> System.out.println(java.math.BigDecimal.ONE);
    java.util.zip.CRC32 crc = new java.util.zip.CRC32();
    try { throw new java.security.GeneralSecurityException(); } catch (java.security.GeneralSecurityException e) {}
    List<java.net.Socket> local = null;
    String sw = switch (o) { case java.util.Set<?> z -> "a"; default -> "b"; };
  }
  void n(@Mark(java.io.Console.class) java.nio.charset.Charset cs) { }
  class Inner { int v = f == null ? 0 : 1; }
  enum E { X { void q() {} }; void q() {} }
  record R(java.util.UUID id) {}
}
