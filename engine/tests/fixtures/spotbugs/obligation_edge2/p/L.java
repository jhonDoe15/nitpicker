package p;

import java.io.*;
import java.sql.*;

public class L {
    private static InputStream S;
    private static Statement STMT;
    private InputStream f0;

    static {
        try {
            ResultSet s = STMT.executeQuery("x");
            s.next();
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
    }

    L(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        s.read();
    }

    void p01(File f, boolean b) {
        try {
            InputStream s = new FileInputStream(f);
            if (b) {
                throw new IllegalStateException();
            }
            s.close();
        } catch (Exception e) {
            return;
        }
    }

    void p02(File f) throws IOException {
        InputStream a = new FileInputStream(f);
        try (InputStream b = new FileInputStream(f)) {
            b.read();
        }
        a.close();
    }

    void p03(File f, Statement st) throws IOException, SQLException {
        InputStream s = new FileInputStream(f);
        st.execute("x");
        Writer w = new FileWriter(f);
        w.write(1);
        w.close();
        s.close();
    }

    void p04(File f) throws IOException {
        InputStream s =
            new FileInputStream(
                f);
        s.read();
    }

    void p05(File f) throws IOException {
        InputStream s = new BufferedInputStream(
            new FileInputStream(
                f), 10);
        s.read();
    }

    void p06(File f) throws IOException {
        use(1,
            new FileInputStream(f));
    }

    void p07(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        try {
            if (b) {
                throw new IllegalStateException();
            }
        } catch (RuntimeException e) {
            return;
        }
        s.close();
    }

    void p08(File f) throws IOException {
        try (ByteArrayInputStream b = new ByteArrayInputStream(new byte[1])) {
            InputStream s = new FileInputStream(f);
        }
    }

    void p09(File f, Statement st) throws SQLException {
        try (ResultSet r = st.executeQuery("x")) {
            r.next();
        }
    }

    void p10(File f) throws IOException {
        try (InputStream s = new FileInputStream(f); OutputStream o = new FileOutputStream(f)) {
            s.read();
        }
    }

    void use(int n, InputStream s) {
    }
}
