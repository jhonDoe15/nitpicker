package p;
interface G<T> { void x(T t) throws Exception; Object y() throws Exception; }
class H implements G<String> {
  public void x(String s) throws Exception {}
  public String y() throws Exception { return ""; }
  public void x(Integer s) throws Exception {}
}
class S { void m() throws Exception {} static void st() throws Exception {} private void pr() throws Exception {} }
class T extends S { void m() throws Exception {} static void st() throws Exception {} private void pr() throws Exception {} }
abstract class U implements G<Integer> { }
class V extends U { public void x(Integer i) throws Exception {} public Object y() throws Exception { return null; } }
class W extends Thread { public void run() { throw new RuntimeException(); } }
class X implements java.io.Closeable { public void close() { throw new RuntimeException(); } }
