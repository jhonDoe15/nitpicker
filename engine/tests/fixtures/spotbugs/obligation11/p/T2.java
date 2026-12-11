package p;

import java.io.*;

public class T2 {
    static void sink(Object o) { }
    static class MyR0 extends Reader { public int read(char[] b, int o, int l) { return 0; } public void close() { } }
    void a1(String s) throws Exception { new FileReader(s); new StringReader("x"); }
    void a2(String s) throws Exception { new FileReader(s); sink(new MyR0()); }
    void a3(String s, byte[] b) throws Exception { new FileInputStream(s); new ByteArrayInputStream(b); }
    void a4(String s) throws Exception { new FileWriter(s); new StringWriter(); }
    void a5(String s) throws Exception { new FileWriter(s); new CharArrayWriter(); }
    void a6(String s) throws Exception { new FileOutputStream(s); new ByteArrayOutputStream(); }
    void b1(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new PrintWriter(w, true); }
    void b2(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new PrintWriter(w); }
    void b3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new BufferedInputStream(i, 10); }
    void b4(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new PushbackInputStream(i, 10); }
    void b5(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new BufferedReader(r, 10); }
    void b6(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new FileReader(s); new BufferedReader(r); }
    void b7(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new FileWriter(s); new BufferedWriter(w); }
    void b8(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new FileReader(s); new FileReader(s); new LineNumberReader(r); }
    void b9(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new FileReader(s); new FileReader(s); new LineNumberReader(r, 10); }
    void c1(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new SequenceInputStream(i, i); }
    void c2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); sink(new FilterInputStream(i) { }); }
    void c3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new java.util.zip.InflaterInputStream(i); }
    void c4(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new java.util.zip.CheckedInputStream(i, null); }
    void c5(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new java.util.zip.DeflaterOutputStream(o); }
    void c6(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new PrintStream(o, true); }
}
