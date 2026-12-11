package p;

import java.io.*;

public class Y {
    static void sink(Object o) { }
    static void use(InputStream in) { }
    static void useC(Closeable c) { }
    void inst(InputStream in) { }
    void instC(Closeable c) { }
    Y() { }
    Y(InputStream in) { }
    Y(InputStream a, InputStream b) { }
    void a2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new BufferedInputStream(i); }
    void a3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new BufferedInputStream(i); }
    void b2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); use(i); }
    void b1(String s, InputStream i) throws Exception { new FileInputStream(s); use(i); }
    void c2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new Y(i); }
    void c3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new Y(i); }
    void d3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new Y(i, i); }
    void d5(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new Y(i, i); }
    void e2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new SequenceInputStream(i, i); }
    void e3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new SequenceInputStream(i, i); }
    void e5(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new SequenceInputStream(i, i); }
    void f2(String s) throws Exception { FileInputStream x = new FileInputStream(s); new FileInputStream(s); useC(x); }
    void g2(String s) throws Exception { FileInputStream x = new FileInputStream(s); new FileInputStream(s); instC(x); }
    void h2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); inst(i); }
    void k2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new InputStreamReader(i); }
    void k3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new InputStreamReader(i); }
    void m2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); sink(new DataInputStream(i)); }
    void m3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); sink(new DataInputStream(i)); }
    void q2(String s) throws Exception { FileInputStream x = new FileInputStream(s); new FileInputStream(s); new BufferedInputStream(x); }
    void q3(String s) throws Exception { FileInputStream x = new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new BufferedInputStream(x); }
    void w3(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new FileWriter(s); new BufferedWriter(w); }
    void w3b(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new FileWriter(s); new BufferedWriter(w, 10); }
}
