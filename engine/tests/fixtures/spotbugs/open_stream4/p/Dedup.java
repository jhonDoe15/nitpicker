package p;

import java.io.*;
import java.nio.file.*;
import java.util.stream.*;

public class Dedup {
    static final String NAME = "data.bin";
    static final java.nio.charset.Charset CS = java.nio.charset.StandardCharsets.UTF_8;
    void closedThenLeak(String n, String m) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        a.close();
        FileInputStream b = new FileInputStream(m);
        b.read();
    }
    void leakThenClosed(String n, String m) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        FileInputStream b = new FileInputStream(m);
        a.read();
        b.close();
    }
    void leakClosedLeak(String n, String m) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        FileInputStream b = new FileInputStream(m);
        FileInputStream c = new FileInputStream(m);
        a.read();
        b.close();
        c.read();
    }
    void inOut(String n, String m) throws IOException {
        FileOutputStream o = new FileOutputStream(m);
        FileInputStream a = new FileInputStream(NAME);
        a.read(); o.write(1);
    }
    void readerStream(String n, String m) throws IOException {
        FileReader r = new FileReader(m);
        FileInputStream a = new FileInputStream(NAME);
        a.read(); r.read();
    }
    void readerReader(String n, String m) throws IOException {
        FileReader r = new FileReader(m);
        FileReader r2 = new FileReader(NAME);
        r.read(); r2.read();
    }
    void bufAndFile(String n, String m) throws IOException {
        BufferedInputStream r = new BufferedInputStream(new FileInputStream(m));
        FileInputStream r2 = new FileInputStream(NAME);
        r.read(); r2.read();
    }
    void sameLineTwo(String n, String m) throws IOException { FileInputStream a = new FileInputStream(NAME); FileInputStream b = new FileInputStream(m); a.read(); b.read(); }
    void branchTwo(String n, String m, boolean k) throws IOException {
        FileInputStream a;
        if (k) {
            a = new FileInputStream(NAME);
        } else {
            a = new FileInputStream(m);
        }
        a.read();
    }
    void loopTwo(String n, String[] ms) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        for (String m : ms) {
            FileInputStream b = new FileInputStream(m);
            b.read();
        }
        a.read();
    }
    void chain3Close(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        InputStreamReader r = new InputStreamReader(f);
        BufferedReader b = new BufferedReader(r);
        r.close();
    }
    void chain3CloseInner(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        InputStreamReader r = new InputStreamReader(f);
        BufferedReader b = new BufferedReader(r);
        f.close();
    }
    void chain2CloseInner(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedInputStream b = new BufferedInputStream(f);
        f.close();
    }
    void inlineMulti(String n) throws IOException {
        BufferedReader b = new BufferedReader(
            new InputStreamReader(
                new FileInputStream(NAME), CS));
        b.read();
    }
    void inlineMultiClosed(String n) throws IOException {
        BufferedReader b = new BufferedReader(
            new InputStreamReader(
                new FileInputStream(NAME), CS));
        b.close();
    }
    void wrapperAfterThrowCall(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedReader b = new BufferedReader(
            new InputStreamReader(f, CS));
        b.read();
    }
    void tmpWrapperClosed(String n) throws IOException {
        new BufferedInputStream(new FileInputStream(NAME)).close();
    }
    void wrapThenParam(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedInputStream b = new BufferedInputStream(f);
        consume(b);
    }
    void consume(InputStream i) {}
    void wrapThenParamInner(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedInputStream b = new BufferedInputStream(f);
        consume(f);
        b.read();
    }
    void wrapRet(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedInputStream b = new BufferedInputStream(f);
        b.read();
        f.close();
    }
    void tmp(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        int x = new BufferedInputStream(f).read();
    }
    void filesLines(Path p) throws IOException { Stream<String> s = Files.lines(p); s.count(); }
    void filesWalk(Path p) throws IOException { Stream<Path> s = Files.walk(p); s.count(); }
    void filesList(Path p) throws IOException { Stream<Path> s = Files.list(p); s.count(); }
    void dirStream(Path p) throws IOException { DirectoryStream<Path> s = Files.newDirectoryStream(p); s.iterator(); }
    void chanIn(InputStream i) throws IOException { java.nio.channels.ReadableByteChannel s = java.nio.channels.Channels.newChannel(i); s.isOpen(); }
    void byteChan(Path p) throws IOException { java.nio.channels.SeekableByteChannel s = Files.newByteChannel(p); s.size(); }
    void psString(String n) throws IOException { PrintStream s = new PrintStream(NAME); s.write(1); }
    void scannerIn(String n) throws IOException { java.util.Scanner s = new java.util.Scanner(new FileInputStream(NAME)); s.next(); }
    void formatter(String n) throws IOException { java.util.Formatter s = new java.util.Formatter(NAME); s.flush(); }
    void seq(String n) throws IOException { SequenceInputStream s = new SequenceInputStream(new FileInputStream(NAME), new FileInputStream(NAME)); s.read(); }
    void pushback(String n) throws IOException { PushbackInputStream s = new PushbackInputStream(new FileInputStream(NAME)); s.read(); }
    void lineNum(String n) throws IOException { LineNumberReader s = new LineNumberReader(new FileReader(NAME)); s.read(); }
    void pipedOut() throws IOException { PipedOutputStream s = new PipedOutputStream(); s.write(1); }
    void myIn() throws IOException { MyIn s = new MyIn(); s.read(); }
    void myBais(byte[] b) throws IOException { MyBais s = new MyBais(b); s.read(); }
    void myWriter() throws IOException { MyW s = new MyW(); s.write(1); }
    void sbis() throws IOException { java.io.StringBufferInputStream s = new java.io.StringBufferInputStream("x"); s.read(); }
    void console() throws IOException { Reader s = new InputStreamReader(System.in); s.read(); }
    void sysOutWriter() throws IOException { Writer s = new OutputStreamWriter(System.out); s.write(1); }
    void gzOut(OutputStream o) throws IOException { java.util.zip.GZIPOutputStream s = new java.util.zip.GZIPOutputStream(o); s.write(1); }
    void gzOutBaos() throws IOException { java.util.zip.GZIPOutputStream s = new java.util.zip.GZIPOutputStream(new ByteArrayOutputStream()); s.write(1); }
    void isrBais(byte[] b) throws IOException { Reader s = new InputStreamReader(new ByteArrayInputStream(b)); s.read(); }
    void bufFile(String n) throws IOException { BufferedWriter s = new BufferedWriter(new OutputStreamWriter(new FileOutputStream(NAME))); s.write(1); }
    void thread() { Thread t = new Thread(() -> {}); t.start(); }
    static class MyIn extends InputStream { public int read() { return 0; } }
    static class MyBais extends ByteArrayInputStream { MyBais(byte[] b) { super(b); } }
    static class MyW extends Writer { public void write(char[] c, int o, int l) {} public void flush() {} public void close() {} }
}
