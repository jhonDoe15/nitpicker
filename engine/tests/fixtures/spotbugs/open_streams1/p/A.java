package p;

import java.io.*;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.function.Supplier;
import java.util.zip.GZIPInputStream;

public class A {
    private InputStream kept;
    private InputStream[] slots = new InputStream[1];

    void neverClosed(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        in.read();
    }

    void writerNeverClosed(File f) throws IOException {
        FileWriter out = new FileWriter(f);
        out.write("x");
    }

    void outputNeverClosed(File f) throws IOException {
        FileOutputStream out = new FileOutputStream(f);
        out.write(1);
    }

    void dropped(File f) throws IOException {
        new FileInputStream(f);
    }

    void oneBranch(File f, boolean b) throws IOException {
        FileInputStream in = new FileInputStream(f);
        if (b) {
            in.close();
        }
    }

    void wrapped(File f) throws IOException {
        BufferedReader r = new BufferedReader(new FileReader(f));
        r.readLine();
    }

    void printed(File f) throws IOException {
        PrintWriter w = new PrintWriter(new FileWriter(f));
        w.println("x");
    }

    void nio(Path p) throws IOException {
        InputStream in = Files.newInputStream(p);
        in.read();
    }

    Supplier<Integer> lambda(File f) {
        return () -> {
            try {
                FileInputStream in = new FileInputStream(f);
                return in.read();
            } catch (IOException e) {
                return -1;
            }
        };
    }

    void reassigned(File f, File g) throws IOException {
        FileInputStream in = new FileInputStream(f);
        in = new FileInputStream(g);
        in.close();
    }

    void two(File f, File g) throws IOException {
        FileInputStream a = new FileInputStream(f);
        FileInputStream b = new FileInputStream(g);
        a.close();
    }

    void closed(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        in.read();
        in.close();
    }

    void finallyClosed(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        try {
            in.read();
        } finally {
            in.close();
        }
    }

    void resources(File f) throws IOException {
        try (FileInputStream in = new FileInputStream(f)) {
            in.read();
        }
    }

    InputStream returned(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        return in;
    }

    void stored(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        kept = in;
    }

    void storedInArray(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        slots[0] = in;
    }

    void passed(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        helper(in);
    }

    void passedQuiet(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        quiet(in);
    }

    void helper(InputStream in) throws IOException {
        in.close();
    }

    void quiet(InputStream in) {
    }

    void bytes(byte[] data) throws IOException {
        ByteArrayInputStream in = new ByteArrayInputStream(data);
        in.read();
    }

    void stringReader(String s) throws IOException {
        BufferedReader r = new BufferedReader(new StringReader(s));
        r.readLine();
    }

    void overParameter(InputStream raw) throws IOException {
        GZIPInputStream z = new GZIPInputStream(raw);
        z.read();
    }

    void random(File f) throws IOException {
        RandomAccessFile r = new RandomAccessFile(f, "r");
        r.read();
    }

    void socket(Socket s) throws IOException {
        InputStream in = s.getInputStream();
        in.read();
    }
}
