package p;

import java.io.*;
import java.util.*;

public class H {
    void m01(File f, List<File> all) throws IOException {
        Reader r = new FileReader(f);
        for (File x : all) {
            InputStream s = new FileInputStream(x);
        }
    }

    void m02(File f, List<File> all) throws IOException {
        InputStream r = new FileInputStream(f);
        for (File x : all) {
            InputStream s = new FileInputStream(x);
        }
    }

    void m03(File f, List<File> all) throws IOException {
        for (File x : all) {
            InputStream s = new FileInputStream(x);
        }
        Reader r = new FileReader(f);
    }

    void m04(File f) throws IOException {
        InputStream a = new FileInputStream(f);
        InputStream b = new FileInputStream(f);
        InputStream c = new FileInputStream(f);
    }

    void m05(File f) throws IOException {
        InputStream a = new FileInputStream(f);
        InputStream b = new FileInputStream(f);
        InputStream c = new FileInputStream(f);
        InputStream d = new FileInputStream(f);
        InputStream e = new FileInputStream(f);
        InputStream g = new FileInputStream(f);
        InputStream h = new FileInputStream(f);
        InputStream i = new FileInputStream(f);
        InputStream j = new FileInputStream(f);
        InputStream k = new FileInputStream(f);
    }

    void m06(File f, List<File> all) throws IOException {
        for (File x : all) {
            InputStream s = new FileInputStream(x);
            s.close();
        }
        Reader r = new FileReader(f);
    }

    void m07(File f, int n) throws IOException {
        InputStream s = new FileInputStream(f);
        for (int i = 0; i < n; i++) {
            s.close();
        }
    }

    void m08(File f, int n, InputStream o) throws IOException {
        for (int i = 0; i < n; i++) {
            o.close();
        }
        InputStream s = new FileInputStream(f);
    }

    void m09(File f, List<File> all) throws IOException {
        for (File x : all) {
            InputStream s = new FileInputStream(x);
            s.read();
            s.close();
        }
    }

    void m10(File f, List<File> all) throws IOException {
        for (File x : all) {
            InputStream s = new FileInputStream(x);
            try {
                s.read();
            } finally {
                s.close();
            }
        }
        InputStream t = new FileInputStream(f);
    }
}
