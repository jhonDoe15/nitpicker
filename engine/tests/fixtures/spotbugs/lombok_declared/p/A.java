package p;
import lombok.Cleanup;
import lombok.Synchronized;
import java.io.*;
public class A {
  @Synchronized String[] a(boolean c) { if (c) return null; return new String[0]; }
  String[] b(InputStream in) throws IOException { @Cleanup InputStream s = in; if (s.read() > 0) return null; return new String[0]; }
  void c(AutoCloseable r) throws Exception { @Cleanup AutoCloseable s = r; s.hashCode(); }
  void d(InputStream in) throws Exception { @Cleanup InputStream s = in; s.hashCode(); }
  @Synchronized void e() throws Exception { System.gc(); }
  String[] f() { return null; }
}
