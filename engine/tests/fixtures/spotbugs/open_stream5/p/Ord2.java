package p;

import java.io.*;

public class Ord2 {
    static final String NAME = "data.bin";
    void b3(String n, int k) throws IOException {
        if (k == 1) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        } else if (k == 2) {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        } else {
            FileInputStream c = new FileInputStream(NAME);
            c.read();
        }
    }
    void b3b(String n, int k) throws IOException {
        if (k == 1) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        } else if (k == 2) {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        }
        FileInputStream c = new FileInputStream(NAME);
        c.read();
    }
    void b3c(String n, int k) throws IOException {
        FileInputStream c = new FileInputStream(NAME);
        c.read();
        if (k == 1) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        } else {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        }
    }
    void sw(String n, int k) throws IOException {
        switch (k) {
            case 1: { FileInputStream a = new FileInputStream(NAME); a.read(); break; }
            case 2: { FileInputStream b = new FileInputStream(NAME); b.read(); break; }
            default: { FileInputStream c = new FileInputStream(NAME); c.read(); }
        }
    }
    void tc(String n) throws IOException {
        try {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        } catch (IOException e) {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        }
    }
    void tcc(String n) throws IOException {
        try {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
            a.close();
        } catch (IOException e) {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        }
    }
    void tf(String n) throws IOException {
        try {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        } finally {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        }
    }
    void lp(String n, int k) throws IOException {
        for (int i = 0; i < k; i++) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        }
        FileInputStream b = new FileInputStream(NAME);
        b.read();
    }
    void ifthen(String n, boolean k) throws IOException {
        if (k) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
            return;
        }
        FileInputStream b = new FileInputStream(NAME);
        b.read();
    }
    void ifthen2(String n, boolean k) throws IOException {
        if (k) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        }
        if (k) {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        }
    }
    void ifelseThenAfter(String n, boolean k) throws IOException {
        FileInputStream z = null;
        if (k) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        } else {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        }
    }
    void exclClosedOne(String n, boolean k) throws IOException {
        if (k) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
        } else {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
            b.close();
        }
    }
    void exclClosedOther(String n, boolean k) throws IOException {
        if (k) {
            FileInputStream a = new FileInputStream(NAME);
            a.read();
            a.close();
        } else {
            FileInputStream b = new FileInputStream(NAME);
            b.read();
        }
    }
}
