package p;

import java.io.*;

public class U {
    static void sink(Object o) { }
    static class MyR extends Reader { MyR(Reader r) { } public int read(char[] b, int o, int l) { return 0; } public void close() { } }
    static class MyBR extends BufferedReader { MyBR(Reader r) { super(r); } }
    static class MyW extends Writer { MyW(Writer w) { } public void write(char[] b, int o, int l) { } public void flush() { } public void close() { } }
    static class MyPW extends PrintWriter { MyPW(Writer w) { super(w); } }
    static class MyIS extends FilterInputStream { MyIS(InputStream i) { super(i); } }
    void x00n2(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new LineNumberReader(r); }
    void x00n3(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new FileReader(s); new LineNumberReader(r); }
    void x01n2(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new PushbackReader(r); }
    void x01n3(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new FileReader(s); new PushbackReader(r); }
    void x02n2(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); sink(new MyR(r)); }
    void x02n3(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new FileReader(s); sink(new MyR(r)); }
    void x03n2(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new MyBR(r); }
    void x03n3(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new FileReader(s); new MyBR(r); }
    void x04n2(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new java.io.StreamTokenizer(r); }
    void x04n3(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new FileReader(s); new java.io.StreamTokenizer(r); }
    void x05n2(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new java.util.Scanner(r); }
    void x05n3(String s, Reader r) throws Exception { new FileReader(s); new FileReader(s); new FileReader(s); new java.util.Scanner(r); }
    void x06n2(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new PrintWriter(w, true); }
    void x06n3(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new FileWriter(s); new PrintWriter(w, true); }
    void x07n2(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); sink(new MyW(w)); }
    void x07n3(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new FileWriter(s); sink(new MyW(w)); }
    void x08n2(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new MyPW(w); }
    void x08n3(String s, Writer w) throws Exception { new FileWriter(s); new FileWriter(s); new FileWriter(s); new MyPW(w); }
    void x09n2(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new OutputStreamWriter(o); }
    void x09n3(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new FileOutputStream(s); new OutputStreamWriter(o); }
    void x10n2(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new PrintWriter(o); }
    void x10n3(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new FileOutputStream(s); new PrintWriter(o); }
    void x11n2(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new PrintStream(o); }
    void x11n3(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new FileOutputStream(s); new PrintStream(o); }
    void x12n2(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); sink(new DataOutputStream(o)); }
    void x12n3(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new FileOutputStream(s); sink(new DataOutputStream(o)); }
    void x13n2(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new java.util.zip.GZIPOutputStream(o); }
    void x13n3(String s, OutputStream o) throws Exception { new FileOutputStream(s); new FileOutputStream(s); new FileOutputStream(s); new java.util.zip.GZIPOutputStream(o); }
    void x14n2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new java.util.zip.GZIPInputStream(i); }
    void x14n3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new java.util.zip.GZIPInputStream(i); }
    void x15n2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new ObjectInputStream(i); }
    void x15n3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new ObjectInputStream(i); }
    void x16n2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new PushbackInputStream(i); }
    void x16n3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new PushbackInputStream(i); }
    void x17n2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); sink(new MyIS(i)); }
    void x17n3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); sink(new MyIS(i)); }
    void x18n2(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new java.util.Scanner(i); }
    void x18n3(String s, InputStream i) throws Exception { new FileInputStream(s); new FileInputStream(s); new FileInputStream(s); new java.util.Scanner(i); }
}
