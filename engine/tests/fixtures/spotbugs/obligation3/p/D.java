package p;

import java.io.*;
import java.util.*;

public class D {
    void f01(File f) throws IOException {
        Writer w = new FileWriter(f);
        iWriter(w);
    }

    void f02(File f) throws IOException {
        FileInputStream s = new FileInputStream(f);
        iFis(s);
    }

    void f03(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new Other2().clo(s);
    }

    void f05(File f, InputStream other) throws IOException {
        InputStream s = new FileInputStream(f);
        sPair(other, s);
    }

    void f06(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        iAuto(s);
    }

    void f07(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        iGen(s);
    }

    void f08(File f) throws IOException {
        Reader r = new FileReader(f);
        iClo2(1, r);
    }

    void f09(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        Closer c = new Closer();
        c.register(s);
    }

    void f10(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        iFace(s);
    }

    void f11(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        super.equals(s);
    }

    void f12(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        IFace x = null;
        x.take(s);
    }

    void f13(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        IFace x = null;
        x.takeIn(s);
    }

    void f14(File f) throws IOException {
        InputStream s = new FileInputStream(f);
        new D().iClo(s);
    }

    void iWriter(Writer x) {
    }

    void iFis(FileInputStream x) {
    }

    void iAuto(AutoCloseable x) {
    }

    <T extends Closeable> void iGen(T x) {
    }

    void iClo(Closeable x) {
    }

    void iClo2(int n, Closeable x) {
    }

    static void sPair(InputStream a, Object b) {
    }

    void iFace(Object x) {
    }

    interface IFace {
        void take(Closeable c);

        void takeIn(InputStream c);
    }
}
