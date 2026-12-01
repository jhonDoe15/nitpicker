package p;

import java.io.*;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.zip.GZIPInputStream;

public class A {
    void separate(File f) throws IOException {
        FileInputStream raw = new FileInputStream(f);
        BufferedInputStream in = new BufferedInputStream(raw);
        in.read();
    }

    void separateClosed(File f) throws IOException {
        FileInputStream raw = new FileInputStream(f);
        BufferedInputStream in = new BufferedInputStream(raw);
        in.read();
        in.close();
    }

    void gzip(File f) throws IOException {
        GZIPInputStream z = new GZIPInputStream(new FileInputStream(f));
        z.read();
    }

    void gzipClosed(File f) throws IOException {
        GZIPInputStream z = new GZIPInputStream(new FileInputStream(f));
        z.close();
    }

    void twoUnclosed(File f, File g) throws IOException {
        FileInputStream a = new FileInputStream(f);
        FileOutputStream b = new FileOutputStream(g);
        b.write(a.read());
    }

    void outNio(Path p) throws IOException {
        OutputStream out = Files.newOutputStream(p);
        out.write(1);
    }

    void readerNio(Path p) throws IOException {
        BufferedReader r = Files.newBufferedReader(p);
        r.readLine();
    }

    void resource() throws IOException {
        InputStream in = A.class.getResourceAsStream("/x");
        in.read();
    }

    void url(URL u) throws IOException {
        InputStream in = u.openStream();
        in.read();
    }

    void chars() throws IOException {
        CharArrayReader r = new CharArrayReader(new char[1]);
        r.read();
        CharArrayWriter w = new CharArrayWriter();
        w.write(1);
        StringWriter s = new StringWriter();
        s.write("x");
    }

    void argToConstructor(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        Holder h = new Holder(in);
    }

    void argToStream(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        SequenceInputStream s = new SequenceInputStream(in, in);
        s.close();
    }

    static class Holder {
        Holder(InputStream in) {
        }
    }
}
