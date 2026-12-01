package p;

import java.io.*;
import java.nio.file.*;

public class A {
    void sameType(File f, File g, File h) throws IOException {
        FileInputStream a = new FileInputStream(f);
        FileInputStream b = new FileInputStream(g);
        FileInputStream c = new FileInputStream(h);
        a.read(); b.read(); c.read();
    }
    void sameTypeDropped(File f, File g) throws IOException {
        new FileInputStream(f);
        new FileInputStream(g);
    }
    void sameTypeLoop(File f, File g, boolean x) throws IOException {
        FileInputStream a = new FileInputStream(f);
        a.read();
        if (x) {
            FileInputStream b = new FileInputStream(g);
            b.read();
        }
    }
    void pw(String n) throws IOException {
        PrintWriter w = new PrintWriter(n);
        w.print(1);
    }
    void pwFile(File n) throws IOException {
        PrintWriter w = new PrintWriter(n);
        w.print(1);
    }
    void pwTwo(String n, String m) throws IOException {
        PrintWriter w = new PrintWriter(n);
        PrintWriter v = new PrintWriter(m);
        w.print(1);
    }
    void ps(String n) throws IOException {
        PrintStream w = new PrintStream(n);
        w.print(1);
    }
    void diffTypes(File f, File g) throws IOException {
        FileInputStream a = new FileInputStream(f);
        BufferedInputStream b = new BufferedInputStream(new FileInputStream(g));
        a.read(); b.read();
    }
    void wrapTypes(File f, File g) throws IOException {
        BufferedInputStream a = new BufferedInputStream(new FileInputStream(f));
        BufferedInputStream b = new BufferedInputStream(new FileInputStream(g));
        a.read(); b.read();
    }
    void typeInTwoLines(File f, File g) throws IOException {
        FileReader a = new FileReader(f);
        FileWriter b = new FileWriter(g);
        FileReader c = new FileReader(g);
        a.read(); b.write(1); c.read();
    }
    void firstClosed(File f, File g) throws IOException {
        FileInputStream a = new FileInputStream(f);
        a.close();
        FileInputStream b = new FileInputStream(g);
        b.read();
    }
    void secondClosed(File f, File g) throws IOException {
        FileInputStream a = new FileInputStream(f);
        a.read();
        FileInputStream b = new FileInputStream(g);
        b.close();
    }
}
