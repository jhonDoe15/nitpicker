package p;

import java.io.*;

public class W {
    static final String NAME = "data.bin";
    static final java.nio.charset.Charset CS = java.nio.charset.StandardCharsets.UTF_8;
    void x1(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedInputStream b = new BufferedInputStream(f);
        b.read();
    }
    void x3(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedReader b = new BufferedReader(new InputStreamReader(f));
        b.read();
    }
    void x4(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedReader b = new BufferedReader(
            new InputStreamReader(f, CS));
        b.read();
    }
    void x5(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedReader b =
            new BufferedReader(new InputStreamReader(f, CS));
        b.read();
    }
    void x6(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedInputStream b =
            new BufferedInputStream(f);
        b.read();
    }
    void x7(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        BufferedReader b = new BufferedReader(
            new InputStreamReader(
                f, CS));
        b.read();
    }
    void x8(String n) throws IOException {
        FileInputStream f = new FileInputStream(NAME);
        InputStreamReader r = new InputStreamReader(f);
        BufferedReader b = new BufferedReader(r);
        b.read();
    }
    void x9(String n) throws IOException {
        BufferedReader b = new BufferedReader(new InputStreamReader(
            new FileInputStream(NAME)));
        b.read();
    }
    void x10(String n) throws IOException {
        BufferedReader b = new BufferedReader(
            new InputStreamReader(new FileInputStream(NAME), CS));
        b.read();
    }
    void x11(String n) throws IOException {
        BufferedReader b = new BufferedReader(new InputStreamReader(
            new FileInputStream(
                n)));
        b.read();
    }
}
