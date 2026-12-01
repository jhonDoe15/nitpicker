package p;

import java.io.*;
import java.sql.*;
import javax.sql.DataSource;
import java.util.zip.ZipFile;

public class A {
    private Connection field;
    Connection helper() { return null; }

    void chained(DataSource d) throws SQLException {
        Statement s = d.getConnection().createStatement();
        s.execute("x");
    }
    void fromHelper() throws SQLException {
        Connection c = helper();
        Statement s = c.createStatement();
        s.execute("x");
    }
    void fromField() throws SQLException {
        Statement s = field.createStatement();
        s.execute("x");
    }
    void fromDs(DataSource d) throws SQLException {
        Connection c = d.getConnection();
        Statement s = c.createStatement();
        s.execute("x");
        c.close();
    }
    void fromDsPrep(DataSource d) throws SQLException {
        Connection c = d.getConnection();
        PreparedStatement s = c.prepareStatement("x");
        s.execute();
        c.close();
    }
    void fromDsCall(DataSource d) throws SQLException {
        Connection c = d.getConnection();
        CallableStatement s = c.prepareCall("x");
        s.execute();
        c.close();
    }
    void zipClosed(File f) throws IOException {
        ZipFile z = new ZipFile(f);
        z.close();
    }
    void zipIn(File f) throws IOException {
        ZipFile z = new ZipFile(f);
        InputStream in = z.getInputStream(z.getEntry("x"));
        in.read();
        z.close();
    }
    void cls() throws IOException {
        InputStream in = A.class.getResourceAsStream("/x");
        in.close();
    }
    void clsLoader() throws IOException {
        InputStream in = A.class.getClassLoader().getResourceAsStream("/x");
        in.read();
    }
    void sysLoader() throws IOException {
        InputStream in = ClassLoader.getSystemResourceAsStream("/x");
        in.read();
    }
    void stmtWrapped(DataSource d) throws SQLException {
        Connection c = d.getConnection();
        try (c) {
            c.getAutoCommit();
        }
    }
    void nullTest(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        if (in == null) {
            return;
        }
        in.close();
    }
    void nullFlip(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        if (null != in) {
            in.close();
        }
    }
    void methodOnNew(File f) throws IOException {
        InputStream in = new BufferedInputStream(new FileInputStream(f));
        in.available();
    }
    void sbArg(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        String s = String.valueOf(in);
    }
    void closeOther(File f, File g) throws IOException {
        FileInputStream a = new FileInputStream(f);
        FileInputStream b = new FileInputStream(g);
        a.close();
        b.close();
        a = null;
    }
    void switchy(File f, int i) throws IOException {
        FileInputStream in = new FileInputStream(f);
        switch (i) {
            case 1: in.close(); break;
            default: break;
        }
    }
    void throwing(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        throw new IOException("x");
    }
    void whileTrue(File f) throws IOException {
        FileInputStream in = new FileInputStream(f);
        while (true) {
            in.read();
        }
    }
}
