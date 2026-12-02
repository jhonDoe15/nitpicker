package p;

import java.io.*;

public class Init {
    static final String NAME = "data.bin";
    Init() throws IOException {}
    interface I { default void m() throws IOException { FileInputStream in = new FileInputStream("x"); in.read(); } }
    enum E { A; void m() throws IOException { FileInputStream in = new FileInputStream("x"); in.read(); } }
    void anon() { Runnable r = new Runnable() { public void run() { try { FileInputStream in = new FileInputStream("x"); in.read(); } catch (IOException e) { } } }; r.run(); }
    void local() { class L { void m() throws IOException { FileInputStream in = new FileInputStream("x"); in.read(); } } }
    void inLambdaInLambda() { Runnable r = () -> { Runnable q = () -> { try { FileInputStream in = new FileInputStream("x"); in.read(); } catch (IOException e) { } }; q.run(); }; r.run(); }
    record R(int a) { R { try { FileInputStream in = new FileInputStream("x"); in.read(); } catch (IOException e) { } } }
}
