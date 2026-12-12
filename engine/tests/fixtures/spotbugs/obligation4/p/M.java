package p;

import java.io.*;
import java.sql.*;

public class M {
    private Object field;

    void q01(File f) throws IOException {
        FileOutputStream s = new FileOutputStream(f);
        s.getChannel();
    }

    void q02(File f) throws IOException {
        FileInputStream s = new FileInputStream(f);
        s.getFD();
    }

    void q03(Connection c) throws SQLException {
        CallableStatement s = c.prepareCall("x", 1, 2);
        s.execute();
    }

    void q04(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Object x = s;
        field = x;
    }

    Object q05(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Object x = s;
        return x;
    }

    void q06(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Object x = s;
        sClo((Closeable) x);
    }

    void q07(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        Writer w = new FileWriter(f);
        w.write(1);
        if (b) {
            w.close();
        }
        s.close();
    }

    void q08(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Object x = new Object();
        if (x != null) {
            s.close();
        }
    }

    void q09(File f, InputStream o) throws IOException {
        Object x = o;
        InputStream s = new FileInputStream(f);
        if (x != null) {
            s.close();
        }
    }

    void q10(File f, Object o) throws IOException {
        InputStream s = new FileInputStream(f);
        if (o instanceof InputStream && o != null) {
            s.close();
        }
    }

    void q11(File f) throws IOException {
        FileInputStream s = new FileInputStream(f);
        s.getChannel().size();
        s.close();
    }

    static void sClo(Closeable c) {
    }
}
