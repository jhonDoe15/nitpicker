package p;

import java.io.*;
import java.nio.file.*;
import java.sql.*;

public class A {
    void twoConns(String u, String v) throws SQLException {
        Connection a = DriverManager.getConnection(u);
        Connection b = DriverManager.getConnection(v);
        a.getAutoCommit(); b.getAutoCommit();
    }
    void twoStmts(String u) throws SQLException {
        Connection a = DriverManager.getConnection(u);
        Statement s = a.createStatement();
        Statement t = a.createStatement();
        a.close();
    }
    void stmtAndPrepared(String u) throws SQLException {
        Connection a = DriverManager.getConnection(u);
        Statement s = a.createStatement();
        PreparedStatement t = a.prepareStatement("x");
        a.close();
    }
    void callAndPrepared(String u) throws SQLException {
        Connection a = DriverManager.getConnection(u);
        CallableStatement s = a.prepareCall("x");
        PreparedStatement t = a.prepareStatement("x");
        a.close();
    }
    void callTypes(Path p) throws IOException {
        InputStream a = Files.newInputStream(p);
        BufferedReader b = Files.newBufferedReader(p);
        Reader c = new FileReader(p.toFile());
        BufferedWriter d = Files.newBufferedWriter(p);
        Writer e = new FileWriter(p.toFile());
        OutputStream f = Files.newOutputStream(p);
        InputStream g = A.class.getResourceAsStream("/x");
        a.read(); b.read(); c.read(); d.write(1); e.write(1); f.write(1); g.read();
    }
    void zips(File f, File g) throws IOException {
        java.util.zip.ZipFile a = new java.util.zip.ZipFile(f);
        java.util.jar.JarFile b = new java.util.jar.JarFile(g);
        a.size(); b.size();
    }
    void readers(File f, File g) throws IOException {
        InputStreamReader a = new InputStreamReader(new FileInputStream(f));
        FileInputStream b = new FileInputStream(g);
        a.read(); b.read();
    }
    void sameLine(File f, File g) throws IOException {
        FileInputStream a = new FileInputStream(f), b = new FileInputStream(g);
        a.read(); b.read();
    }
}
