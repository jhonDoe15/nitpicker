package p;

import java.io.*;
import java.util.*;

public class C {
    static class HObj {
        HObj(Object x) {
        }
    }

    static class HClo {
        HClo(Closeable x) {
        }
    }

    static class HAuto {
        HAuto(AutoCloseable x) {
        }
    }

    static class HFis {
        HFis(FileInputStream x) {
        }
    }

    static class HTwo {
        HTwo(int n, InputStream x) {
        }
    }

    void e01(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new HObj(s);
    }

    void e02(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new HClo(s);
    }

    void e03(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new HAuto(s);
    }

    void e04(File f) throws IOException {
        FileInputStream s = new FileInputStream(f);
        new HFis(s);
    }

    void e05(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new HTwo(1, s);
    }

    void e06(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        sAuto(s);
    }

    void e07(File f) throws IOException {
        FileInputStream s = new FileInputStream(f);
        sFis(s);
    }

    void e08(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        sGen(s);
    }

    void e09(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        iClo(s);
    }

    void e10(File f) throws IOException {
        Reader r = new FileReader(f);
        sClo(r);
    }

    void e11(File f) throws IOException {
        Reader r = new FileReader(f);
        sObj2(1, r);
    }

    void e12(File f) throws IOException {
        Writer w = new FileWriter(f);
        sWriter(w);
    }

    void e13(File f) throws IOException {
        Writer w = new FileWriter(f);
        sTwo(w, w);
    }

    void e14(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        int n = sInt(s);
    }

    void e15(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        sVarargs(s);
    }

    void e16(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Collections.singletonList(s);
    }

    void e17(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new Thread(() -> System.out.println(s)).start();
    }

    void e18(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        sIn(s, 1);
    }

    void e19(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new InputStreamReader(s);
    }

    void e20(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Ext.take(s);
    }

    static void sAuto(AutoCloseable x) {
    }

    static void sFis(FileInputStream x) {
    }

    static <T extends Closeable> void sGen(T x) {
    }

    void iClo(Closeable x) {
    }

    static void sClo(Closeable x) {
    }

    static void sObj2(int n, Object x) {
    }

    static void sWriter(Writer x) {
    }

    static void sTwo(Writer x, Object y) {
    }

    static int sInt(InputStream x) {
        return 1;
    }

    static void sVarargs(InputStream... x) {
    }

    static void sIn(InputStream x, int n) {
    }
}
