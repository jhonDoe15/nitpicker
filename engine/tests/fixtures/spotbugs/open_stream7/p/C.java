package p;

import java.io.*;

public class C {
    static final String NAME = "data.bin";
    void ch(String n) throws IOException { FileInputStream s = new FileInputStream(NAME); s.getChannel(); }
    void chv(String n) throws IOException { FileInputStream s = new FileInputStream(NAME); Object o = s.getChannel(); }
    void fd(String n) throws IOException { FileInputStream s = new FileInputStream(NAME); s.getFD(); }
    void avail(String n) throws IOException { FileInputStream s = new FileInputStream(NAME); s.available(); }
    void lines(String n) throws IOException { BufferedReader s = new BufferedReader(new FileReader(NAME)); s.lines(); }
    void linesv(String n) throws IOException { BufferedReader s = new BufferedReader(new FileReader(NAME)); Object o = s.lines().count(); }
    void rab(String n) throws IOException { FileInputStream s = new FileInputStream(NAME); s.readAllBytes(); }
    void tt(String n, OutputStream o) throws IOException { FileInputStream s = new FileInputStream(NAME); s.transferTo(o); }
    void toStr(String n) throws IOException { FileInputStream s = new FileInputStream(NAME); s.toString(); }
    void hash(String n) throws IOException { FileInputStream s = new FileInputStream(NAME); s.hashCode(); }
    void getCh(String n) throws IOException { FileOutputStream s = new FileOutputStream(NAME); s.getChannel(); }
    void raf(String n) throws IOException { FileInputStream s = new FileInputStream(NAME); s.skip(1); s.mark(1); }
    void chOnly(String n) throws IOException { FileInputStream s = new FileInputStream(NAME); java.nio.channels.FileChannel c = s.getChannel(); c.size(); }
    void chClosed(String n) throws IOException { FileInputStream s = new FileInputStream(NAME); java.nio.channels.FileChannel c = s.getChannel(); c.close(); }
    void tmpCh(String n) throws IOException { java.nio.channels.FileChannel c = new FileInputStream(NAME).getChannel(); c.size(); }
    void tmpToStr(String n) throws IOException { new FileInputStream(NAME).toString(); }
    void tmpAvail(String n) throws IOException { int c = new FileInputStream(NAME).available(); }
    void tmpHash(String n) throws IOException { int c = new FileInputStream(NAME).hashCode(); }
}
