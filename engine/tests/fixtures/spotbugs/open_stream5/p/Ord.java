package p;

import java.io.*;

public class Ord {
    static final String NAME = "data.bin";
    void v1(String n, String m, boolean k) throws IOException {
        FileInputStream a;
        if (k) {
            a = new FileInputStream(NAME);
        } else {
            a = new FileInputStream(m);
        }
        a.read();
    }
    void v2(String n, String m, boolean k) throws IOException {
        if (k) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        } else {
            FileInputStream b = new FileInputStream(m);
            b.read();
        }
    }
    void v3(String n, String m, boolean k) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        a.read();
        FileInputStream b = new FileInputStream(m);
        b.read();
    }
    void v4(String n, String m, boolean k) throws IOException {
        FileInputStream a;
        a = new FileInputStream(NAME);
        a.read();
        a = new FileInputStream(m);
        a.read();
    }
    void v5(String n, String m, boolean k) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        a.read();
        if (k) {
            a = new FileInputStream(m);
            a.read();
        }
    }
    void v6(String n, String m, boolean k) throws IOException {
        FileInputStream a = null;
        if (k) {
            a = new FileInputStream(NAME);
        }
        if (!k) {
            a = new FileInputStream(m);
        }
        a.read();
    }
    void v7(String n, String m, boolean k) throws IOException {
        FileInputStream a = k ? new FileInputStream(NAME) : new FileInputStream(m);
        a.read();
    }
    void v8(String n, String m, boolean k) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        FileInputStream b = new FileInputStream(m);
        a.read();
        b.read();
    }
    void v9(String n, String m, boolean k) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        a.close();
        FileInputStream b = new FileInputStream(m);
        FileInputStream c = new FileInputStream(m);
        b.read();
        c.read();
    }
    void v10(String n, String m, boolean k) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        FileInputStream b = new FileInputStream(m);
        b.read();
        a.read();
    }
    void v11(String n, String m, boolean k) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        FileInputStream b = new FileInputStream(m);
        FileInputStream c = new FileInputStream(m);
        c.close();
        a.read();
        b.read();
    }
    void v12(String n, String m, boolean k) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        FileInputStream b = new FileInputStream(m);
        a.close();
        b.read();
    }
    void v13(String n, String m, boolean k) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        FileInputStream b = new FileInputStream(m);
        if (k) { return; }
        a.close();
        b.close();
    }
    void v14(String n, String m, boolean k) throws IOException {
        FileInputStream a = new FileInputStream(NAME);
        FileInputStream b = new FileInputStream(m);
        if (k) { a.close(); return; }
        b.close();
    }
}
