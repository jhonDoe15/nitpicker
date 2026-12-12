package p;

import java.io.*;
import java.util.*;

public class G {
    void k01(File f, InputStream o) throws IOException {
        InputStream s = new FileInputStream(f);
        if (o != null) {
            s.close();
        }
    }

    void k02(File f, Object o) throws IOException {
        InputStream s = new FileInputStream(f);
        if (o != null) {
            s.close();
        }
    }

    void k03(File f, boolean b) throws IOException {
        InputStream s;
        if (b) {
            s = new FileInputStream(f);
        } else {
            s = new FileInputStream(f.getPath());
        }
        s.read();
    }

    void k04(File f, boolean b) throws IOException {
        if (b) {
            InputStream s = new FileInputStream(f);
            s.read();
        } else {
            InputStream t = new FileInputStream(f);
            t.read();
            t.close();
        }
    }

    void k05(File f, int n) throws IOException {
        InputStream s = null;
        for (int i = 0; i < n; i++) {
            s = new FileInputStream(f);
        }
        if (s != null) {
            s.close();
        }
    }

    void k06(File f, List<File> all) throws IOException {
        for (File x : all) {
            InputStream s = new FileInputStream(x);
            s.read();
        }
    }

    void k07(File f, int n) throws IOException {
        InputStream s = new FileInputStream(f);
        for (int i = 0; i < n; i++) {
            InputStream t = new FileInputStream(f);
            t.close();
        }
    }

    void k08(File f, int n) throws IOException {
        while (n > 0) {
            InputStream s = new FileInputStream(f);
            if (n == 3) {
                s.close();
            }
            n--;
        }
    }

    void k09(File f, int n) throws IOException {
        InputStream s = new FileInputStream(f);
        while (n > 0) {
            n--;
        }
    }

    void k10(File f, boolean b) throws IOException {
        InputStream s = new FileInputStream(f);
        if (b) {
            return;
        }
        InputStream t = new FileInputStream(f);
        s.close();
    }

    void k11(File f, Reader o) throws IOException {
        Reader s = new FileReader(f);
        if (o == null) {
            return;
        }
        s.close();
    }

    void k12(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Object x = s;
        if (x != null) {
            s.close();
        }
    }

    void k13(File f, int n) throws IOException {
        for (int i = 0; i < n; i++) {
            InputStream s = new FileInputStream(f);
            if (i > 2) {
                break;
            }
            s.close();
        }
    }
}
