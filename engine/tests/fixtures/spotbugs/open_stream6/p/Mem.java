package p;

import java.io.*;

public class Mem {
    static final String NAME = "data.bin";
    void pr() throws Exception { PipedReader s = new PipedReader(); s.hashCode(); }
    void pw() throws Exception { PipedWriter s = new PipedWriter(); s.hashCode(); }
    void sw() throws Exception { StringWriter s = new StringWriter(); s.hashCode(); }
    void anonBa() throws Exception { InputStream s = new ByteArrayInputStream(new byte[0]) { }; s.hashCode(); }
    void myFilter(InputStream in) throws Exception { FilterInputStream s = new FilterInputStream(in) { }; s.hashCode(); }
    void myFilterNew(String n) throws Exception { FilterInputStream s = new FilterInputStream(new FileInputStream(NAME)) { }; s.hashCode(); }
    void myRd() throws Exception { Reader s = new MyRd(); s.hashCode(); }
    void myOut() throws Exception { OutputStream s = new MyOut(); s.hashCode(); }
    void myBaos() throws Exception { MyBaos s = new MyBaos(); s.hashCode(); }
    void myFilterSub(InputStream in) throws Exception { MyFilter s = new MyFilter(in); s.hashCode(); }
    void tos() throws Exception { java.io.ObjectOutput s = new ObjectOutputStream(new FileOutputStream("x")); s.hashCode(); }
    void iface(String n) throws Exception { Closeable s = new FileInputStream(NAME); s.hashCode(); }
    void obj(String n) throws Exception { Object s = new FileInputStream(NAME); s.hashCode(); }
    void autoc(String n) throws Exception { AutoCloseable s = new FileInputStream(NAME); s.hashCode(); }
    void closeOther(String n) throws Exception { FileInputStream s = new FileInputStream(NAME); s.hashCode(); other().close(); }
    InputStream other() { return null; }
    void closeViaObj(String n) throws Exception { Object s = new FileInputStream(NAME); ((Closeable) s).close(); }
    void closeViaIface(String n) throws Exception { Closeable s = new FileInputStream(NAME); s.close(); }
    void closeViaAC(String n) throws Exception { AutoCloseable s = new FileInputStream(NAME); s.close(); }
    void flushOnly(String n) throws Exception { FileOutputStream s = new FileOutputStream(NAME); s.flush(); }
    void ioutils(String n) throws Exception { FileInputStream s = new FileInputStream(NAME); Util.closeQuietly(s); }
    void viaDup(String n) throws Exception { FileInputStream s = new FileInputStream(NAME); FileInputStream t = s; t.close(); }
    void viaDupLeak(String n) throws Exception { FileInputStream s = new FileInputStream(NAME); FileInputStream t = s; t.read(); }
    void noThrowsClose(String n) { FileInputStream s = null; try { s = new FileInputStream(NAME); s.read(); } catch (IOException e) { } finally { if (s != null) { try { s.close(); } catch (IOException e) { } } } }
    void closeNullCheckInvert(String n) throws Exception { FileInputStream s = new FileInputStream(NAME); if (s == null) { return; } s.close(); }
    void closeNullElse(String n) throws Exception { FileInputStream s = new FileInputStream(NAME); if (s != null) { s.read(); } else { s.close(); } }
    void closeTernary(String n, boolean k) throws Exception { FileInputStream s = new FileInputStream(NAME); if (k) s.close(); else s.close(); }
    void sync(String n) throws Exception { FileInputStream s = new FileInputStream(NAME); synchronized (this) { s.close(); } }
    void closeInLoop(String n, int k) throws Exception { FileInputStream s = new FileInputStream(NAME); for (int i = 0; i < k; i++) { s.read(); } s.close(); }
    void exitCall(String n) throws Exception { FileInputStream s = new FileInputStream(NAME); System.exit(1); }
    void thrower(String n) throws Exception { FileInputStream s = new FileInputStream(NAME); if (n == null) throw new Exception(); s.close(); }
    static class Util { static void closeQuietly(Closeable c) {} }
    static class MyRd extends Reader { public int read(char[] c, int o, int l) { return 0; } public void close() {} }
    static class MyOut extends OutputStream { public void write(int b) {} }
    static class MyBaos extends ByteArrayOutputStream { }
    static class MyFilter extends FilterInputStream { MyFilter(InputStream i) { super(i); } }
}
