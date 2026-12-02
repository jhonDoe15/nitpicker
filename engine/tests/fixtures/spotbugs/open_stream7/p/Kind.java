package p;

import java.io.*;
import java.nio.file.*;

public class Kind {
    static final String NAME = "data.bin";
    void outerReaderRootIn(String n) throws IOException {
        InputStreamReader r = new InputStreamReader(new FileInputStream(NAME));
        FileInputStream b = new FileInputStream(NAME);
        r.read(); b.read();
    }
    void outerReaderRootIn2(String n) throws IOException {
        InputStreamReader r = new InputStreamReader(new FileInputStream(NAME));
        FileReader b = new FileReader(NAME);
        r.read(); b.read();
    }
    void outerWriterRootOut(String n) throws IOException {
        OutputStreamWriter r = new OutputStreamWriter(new FileOutputStream(NAME));
        FileOutputStream b = new FileOutputStream(NAME);
        r.write(1); b.write(1);
    }
    void zipAndIn(String n) throws IOException {
        java.util.zip.ZipFile z = new java.util.zip.ZipFile(NAME);
        FileInputStream b = new FileInputStream(NAME);
        z.size(); b.read();
    }
    void dirAndIn(Path p, String n) throws IOException {
        DirectoryStream<Path> d = Files.newDirectoryStream(p);
        FileInputStream b = new FileInputStream(NAME);
        d.iterator(); b.read();
    }
    void chanAndIn(Path p, String n) throws IOException {
        java.nio.channels.SeekableByteChannel d = Files.newByteChannel(p);
        FileInputStream b = new FileInputStream(NAME);
        d.size(); b.read();
    }
    void dirTwo(Path p) throws IOException {
        DirectoryStream<Path> d = Files.newDirectoryStream(p);
        java.nio.channels.SeekableByteChannel e = Files.newByteChannel(p);
        d.iterator(); e.size();
    }
    void psAndOut(String n) throws IOException {
        PrintStream r = new PrintStream(NAME);
        FileOutputStream b = new FileOutputStream(NAME);
        r.write(1); b.write(1);
    }
    void pwAndOut(String n) throws IOException {
        PrintWriter r = new PrintWriter(NAME);
        FileOutputStream b = new FileOutputStream(NAME);
        r.write(1); b.write(1);
    }
    void pwFile(String n) throws IOException {
        PrintWriter r = new PrintWriter(NAME);
        FileWriter b = new FileWriter(NAME);
        r.write(1); b.write(1);
    }
    void objIn(String n) throws Exception {
        ObjectInputStream r = new ObjectInputStream(new FileInputStream(NAME));
        FileInputStream b = new FileInputStream(NAME);
        r.read(); b.read();
    }
    void seqOrder(String n) throws Exception {
        FileInputStream b = new FileInputStream(NAME);
        FileOutputStream c = new FileOutputStream(NAME);
        FileInputStream d = new FileInputStream(NAME);
        b.read(); c.write(1); d.read();
    }
}
