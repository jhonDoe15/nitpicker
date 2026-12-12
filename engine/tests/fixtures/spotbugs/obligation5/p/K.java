package p;

import java.io.*;

public class K {
    void v1(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        if (b) {
            s.close();
            InputStream t = new FileInputStream(f);
        }
    }

    void v2(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        if (b) {
            s.read();
        } else {
            s.close();
            InputStream t = new FileInputStream(f);
        }
    }

    void v3(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        if (b) {
            s.close();
            InputStream t = new FileInputStream(f);
            InputStream u = new FileInputStream(f);
        }
    }

    void v4(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        if (b) {
            s.read();
        } else {
            s.close();
            InputStream t = new FileInputStream(f);
            InputStream u = new FileInputStream(f);
        }
    }

    void v5(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        if (b) {
            s.close();
            InputStream t = new FileInputStream(f);
            return;
        }
        s.read();
    }

    void v6(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        if (!b) {
            s.read();
            return;
        }
        s.close();
        InputStream t = new FileInputStream(f);
    }

    void v7(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        if (b) {
            s.close();
            s = new FileInputStream(f);
            s.read();
            return;
        }
    }

    void v8(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        s.close();
        if (b) {
            InputStream t = new FileInputStream(f);
            t.close();
        }
    }
}
