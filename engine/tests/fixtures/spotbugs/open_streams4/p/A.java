package p;

import java.io.*;
import java.nio.file.*;
import java.util.zip.GZIPInputStream;

public class A {
    void split(File f) throws IOException {
        GZIPInputStream z = new GZIPInputStream(
            new FileInputStream(f));
        z.read();
    }
    void splitCall(Path p) throws IOException {
        BufferedReader r =
            new BufferedReader(
                new InputStreamReader(
                    Files.newInputStream(p), "UTF-8"));
        r.read();
    }
    void splitAssign(File f) throws IOException {
        FileInputStream in;
        in =
            new FileInputStream(f);
        in.read();
    }
    void bareCall(Path p) throws IOException {
        Files
            .newInputStream(p)
            .read();
    }
    void isr(Path p) throws IOException {
        InputStreamReader r = new InputStreamReader(Files.newInputStream(p));
        r.read();
    }
    void wrapOnDrop(File f) throws IOException {
        FileInputStream raw = new FileInputStream(f);
        new BufferedInputStream(raw);
    }
    void wrapEsc(File f) throws IOException {
        FileInputStream raw = new FileInputStream(f);
        BufferedInputStream b = new BufferedInputStream(raw);
        helper(b);
    }
    void helper(InputStream in) {}

    void three(File f) throws IOException {
        FileInputStream raw = new FileInputStream(f);
        BufferedInputStream b = new BufferedInputStream(raw);
        DataInputStream d = new DataInputStream(b);
        d.read();
    }
    void mixed(File f) throws IOException {
        FileInputStream raw = new FileInputStream(f);
        DataInputStream d = new DataInputStream(new BufferedInputStream(raw));
        d.read();
    }
    void wrapperClosedFirst(File f) throws IOException {
        FileInputStream raw = new FileInputStream(f);
        BufferedInputStream b = new BufferedInputStream(raw);
        b.read();
        b.close();
        BufferedInputStream c = new BufferedInputStream(raw);
    }
    void branchWrap(File f, boolean x) throws IOException {
        FileInputStream raw = new FileInputStream(f);
        InputStream b = raw;
        if (x) {
            b = new BufferedInputStream(raw);
        }
        b.read();
    }
    void gap(File f) throws IOException {
        FileInputStream raw = new FileInputStream(f);
        raw.read();
        BufferedInputStream b = new BufferedInputStream(raw);
        raw.read();
    }
}
