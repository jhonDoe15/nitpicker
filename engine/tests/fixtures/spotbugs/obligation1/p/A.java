package p;

import java.io.*;
import java.net.*;
import java.nio.channels.*;
import java.nio.file.*;
import java.sql.*;
import java.util.jar.*;
import java.util.zip.*;

public class A {
    private Connection conn;
    private Statement st;

    void c01(File f) throws IOException {
        RandomAccessFile r = new RandomAccessFile(f, "r");
        r.read();
    }

    void c02(File f) throws IOException {
        ZipFile z = new ZipFile(f);
        z.size();
    }

    void c03(File f) throws IOException {
        JarFile z = new JarFile(f);
        z.size();
    }

    void c04(String h) throws IOException {
        Socket s = new Socket(h, 80);
        s.getPort();
    }

    void c05() throws IOException {
        ServerSocket s = new ServerSocket(80);
        s.getLocalPort();
    }

    void c06(FileDescriptor d) throws IOException {
        FileInputStream s = new FileInputStream(d);
        s.read();
    }

    void c07(File f) throws IOException {
        MyIn s = new MyIn(f);
        s.read();
    }

    void c08(File f) throws IOException {
        Own s = new Own();
        s.read();
    }

    void c09(File f) throws IOException {
        GZIPOutputStream s = new GZIPOutputStream(new FileOutputStream(f));
        s.write(1);
    }

    void c10(File f) throws IOException {
        FileOutputStream o = new FileOutputStream(f, true);
        o.write(1);
    }

    void c11(String f) throws IOException {
        FileWriter o = new FileWriter(f, true);
        o.write(1);
    }

    void c12(Path p) throws IOException {
        FileChannel c = FileChannel.open(p);
        c.size();
    }

    void c13(Path p) throws IOException {
        InputStream s = Files.newInputStream(p);
        s.read();
    }

    void c14(URL u) throws IOException {
        InputStream s = u.openStream();
        s.read();
    }

    void c15() throws SQLException {
        ResultSet r = st.getResultSet();
        r.next();
    }

    void c16() throws SQLException {
        ResultSet r = st.getGeneratedKeys();
        r.next();
    }

    void c17() throws SQLException {
        ResultSet r = conn.getMetaData().getTables(null, null, null, null);
        r.next();
    }

    void c18(PreparedStatement p) throws SQLException {
        ResultSet r = p.executeQuery();
        r.next();
    }

    void c19() throws SQLException {
        Statement s = conn.createStatement(1, 2);
        s.execute("x");
    }

    void c20(String u) throws SQLException {
        Connection c = DriverManager.getConnection(u);
        c.createStatement();
    }

    void c21(File f) throws IOException {
        FileInputStream s = new FileInputStream(f.getPath());
        s.read();
    }

    void c22(File f) throws IOException {
        PrintWriter w = new PrintWriter(new FileWriter(f));
        w.println();
    }

    void c23(File f) throws IOException {
        Reader r = new InputStreamReader(new FileInputStream(f));
        r.read();
    }

    void c24(File f) throws IOException {
        OutputStream o = new MyOut(f);
        o.write(1);
    }

    void c25(Process p) throws IOException {
        InputStream s = p.getInputStream();
        s.read();
    }

    void c26() throws IOException {
        Socket s = new ServerSocket(80).accept();
        s.getPort();
    }

    void c27(File f) throws IOException {
        java.util.Scanner s = new java.util.Scanner(new FileInputStream(f));
        s.next();
    }

    void c28(File f) throws IOException {
        java.util.Formatter s = new java.util.Formatter(f);
        s.flush();
    }

    void c29(File f) throws IOException {
        Writer w = new OutputStreamWriter(new FileOutputStream(f), "UTF-8");
        w.write(1);
    }

    void c30() throws SQLException {
        st.executeQuery("x");
    }
}
