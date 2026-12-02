package p;

import java.io.*;
import java.nio.file.*;

public class K {
    static final String NAME = "data.bin";
    void rootDiff(String n) throws IOException {
        BufferedReader a = new BufferedReader(new FileReader(NAME));
        BufferedReader b = new BufferedReader(new InputStreamReader(new FileInputStream(NAME)));
        a.read(); b.read();
    }
    void rootDiff2(String n) throws IOException {
        BufferedReader b = new BufferedReader(new InputStreamReader(new FileInputStream(NAME)));
        BufferedReader a = new BufferedReader(new FileReader(NAME));
        a.read(); b.read();
    }
    void rootSame(String n) throws IOException {
        BufferedReader a = new BufferedReader(new FileReader(NAME));
        FileReader b = new FileReader(NAME);
        a.read(); b.read();
    }
    void outerSame(String n) throws IOException {
        BufferedInputStream a = new BufferedInputStream(new FileInputStream(NAME));
        BufferedInputStream b = new BufferedInputStream(Files.newInputStream(Paths.get(NAME)));
        a.read(); b.read();
    }
    void filesTwice(String n) throws IOException {
        InputStream a = Files.newInputStream(Paths.get(NAME));
        InputStream b = Files.newInputStream(Paths.get(NAME));
        a.read(); b.read();
    }
    void filesAndNew(String n) throws IOException {
        InputStream a = Files.newInputStream(Paths.get(NAME));
        InputStream b = new FileInputStream(NAME);
        a.read(); b.read();
    }
    void filesIO(String n) throws IOException {
        InputStream a = Files.newInputStream(Paths.get(NAME));
        BufferedReader b = Files.newBufferedReader(Paths.get(NAME));
        a.read(); b.read();
    }
    void resTwice(String n) throws IOException {
        InputStream a = K.class.getResourceAsStream(NAME);
        InputStream b = K.class.getResourceAsStream(NAME);
        a.read(); b.read();
    }
    void anonTwo() throws IOException {
        InputStream a = new InputStream() { public int read() { return 0; } };
        InputStream b = new InputStream() { public int read() { return 1; } };
        a.read(); b.read();
    }
    void psTwo(String n) throws IOException {
        PrintWriter a = new PrintWriter(NAME);
        PrintWriter b = new PrintWriter(NAME);
        a.write(1); b.write(1);
    }
    void zipTwo(String n) throws IOException {
        java.util.zip.ZipFile a = new java.util.zip.ZipFile(NAME);
        java.util.jar.JarFile b = new java.util.jar.JarFile(NAME);
        a.size(); b.size();
    }
    void wrapSub(String n) throws IOException {
        InputStreamReader a = new InputStreamReader(new FileInputStream(NAME));
        InputStreamReader b = new InputStreamReader(new FileInputStream(NAME));
        a.read(); b.read();
    }
    void notBorrowed(String n, InputStream p) throws IOException {
        InputStreamReader a = new InputStreamReader(p);
        FileInputStream b = new FileInputStream(NAME);
        a.read(); b.read();
    }
    void wrapClosedInner(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedInputStream b = new BufferedInputStream(f);
        b.read();
        b.close();
        f.close();
    }
    void swapClose(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        InputStream b = new BufferedInputStream(f);
        f = null;
        b.close();
    }
    void assignWrap(String n) throws IOException {
        InputStream in = new FileInputStream(NAME);
        in = new BufferedInputStream(in);
        in.read();
    }
    void assignWrapClosed(String n) throws IOException {
        InputStream in = new FileInputStream(NAME);
        in = new BufferedInputStream(in);
        in.close();
    }
    void assignWrapParam(InputStream p) throws IOException {
        InputStream in = p;
        in = new BufferedInputStream(in);
        in.read();
    }
    void assignWrapRetry(String n, boolean z) throws IOException {
        InputStream in = new FileInputStream(NAME);
        if (z) { in = new BufferedInputStream(in); }
        in.close();
    }
    void assignWrapRetry2(String n, boolean z) throws IOException {
        InputStream in = new FileInputStream(NAME);
        if (z) { in = new BufferedInputStream(in); }
        in.read();
    }
    void pushbackWrap(String n) throws IOException {
        PushbackReader r = new PushbackReader(new FileReader(NAME));
        r.read();
    }
}
