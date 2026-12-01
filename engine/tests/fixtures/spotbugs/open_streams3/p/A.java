package p;

import java.io.*;
import java.net.*;
import java.nio.channels.FileChannel;
import java.nio.file.*;
import java.sql.*;
import java.util.*;
import java.util.stream.Stream;
import java.util.zip.ZipFile;

public class A {
    static class Mine extends InputStream {
        public int read() { return -1; }
    }
    void custom() throws IOException {
        Mine m = new Mine();
        m.read();
    }
    void anon() throws IOException {
        InputStream m = new InputStream() { public int read() { return -1; } };
        m.read();
    }
    void bw(Path p) throws IOException {
        BufferedWriter w = Files.newBufferedWriter(p);
        w.write("x");
    }
    void lines(Path p) throws IOException {
        Stream<String> s = Files.lines(p);
        s.count();
    }
    void scanner(File f) throws IOException {
        Scanner s = new Scanner(f);
        s.next();
    }
    void zip(File f) throws IOException {
        ZipFile z = new ZipFile(f);
        z.size();
    }
    void ps(File f) throws IOException {
        PrintStream s = new PrintStream(f);
        s.print(1);
    }
    void proc(Process p) throws IOException {
        InputStream s = p.getInputStream();
        s.read();
    }
    void conn(URL u) throws IOException {
        InputStream s = u.openConnection().getInputStream();
        s.read();
    }
    void loader(ClassLoader c) throws IOException {
        InputStream s = c.getResourceAsStream("x");
        s.read();
    }
    void chan(Path p) throws IOException {
        FileChannel c = FileChannel.open(p);
        c.size();
    }
    void objin(File f) throws IOException {
        ObjectInputStream s = new ObjectInputStream(new FileInputStream(f));
        s.read();
    }
    void printStream() throws IOException {
        PrintStream s = new PrintStream(System.out);
        s.print(1);
    }
    void directNoVar(File f) throws IOException {
        new FileInputStream(f).read();
    }
    void paramCreate(File f) throws IOException {
        helper(new FileInputStream(f));
    }
    void helper(InputStream in) {
    }
    void ternary(File f, boolean b) throws IOException {
        InputStream in = b ? new FileInputStream(f) : null;
        in.read();
    }
    void prep(String url) throws SQLException {
        Connection c = DriverManager.getConnection(url);
        PreparedStatement s = c.prepareStatement("x");
        CallableStatement k = c.prepareCall("x");
        s.close();
        c.close();
    }
    void rs(String url) throws SQLException {
        Connection c = DriverManager.getConnection(url);
        Statement s = c.createStatement();
        ResultSet r = s.executeQuery("x");
        s.close();
        c.close();
    }
    void connClosedStmtOpen(String url) throws SQLException {
        Connection c = DriverManager.getConnection(url);
        try (Statement s = c.createStatement()) {
            s.execute("x");
        }
    }
    Connection retConn(String url) throws SQLException {
        return DriverManager.getConnection(url);
    }
    void twoArg(String url) throws SQLException {
        Connection c = DriverManager.getConnection(url, "a", "b");
        c.getAutoCommit();
    }
    void paramConnection(javax.sql.DataSource d) throws SQLException {
        Connection c = d.getConnection();
        c.getAutoCommit();
    }
    void ctor(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        FileInputStream x;
        x = in;
        x.close();
    }
    void aliasLocal(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        InputStream y = in;
        y.close();
    }
    void sync(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        try {
            in.read();
        } catch (IOException e) {
            in.close();
        }
    }
    void loopOpen(File f) throws IOException {
        for (int i = 0; i < 2; i++) {
            FileInputStream in = new FileInputStream(f);
            in.read();
        }
    }
    void tryRes(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        try (in) {
            in.read();
        }
    }
    void cond(File f, boolean b) throws IOException {
        FileInputStream in = new FileInputStream(f);
        if (b) return;
        in.close();
    }
    void nullCheck(File f) throws IOException {
        FileInputStream in = null;
        try {
            in = new FileInputStream(f);
            in.read();
        } finally {
            if (in != null) in.close();
        }
    }
}
