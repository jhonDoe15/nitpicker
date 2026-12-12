package p.c;

import java.io.PrintStream;
import java.io.OutputStream;

public class T {
    String field = String.format("init %d\n", 1);

    T() {
    }

    T(int x) {
    }

    String trimmed(int a) {
        return String.format("%d\n ".trim(), a);
    }

    String toStr(int a) {
        return String.format("%d\n".toString(), a);
    }

    String localArray(int a) {
        Object[] args = {a};
        return String.format("%d\n", args);
    }

    String explicitArray(int a) {
        return String.format("%d\n", new Object[] {a});
    }

    String sizedArray(int a) {
        return String.format("%d\n", new Object[1]);
    }

    void sameLineDiffCalled(PrintStream out, int a) {
        out.printf("%d\n", a); out.format("%d\n", a);
    }

    void sameLineTwice(PrintStream out, int a) {
        out.printf("%d\n", a); out.printf("%d\n", a);
    }

    void mine(MyPS out, int a) {
        out.printf("%d\n", a);
    }

    void mineOverride(MyPS2 out, int a) {
        out.printf("%d\n", a);
    }

    void chained(StringBuilder sb, int a) {
        sb.append("x")
            .append(String
                .format("%d\n", a));
    }

    void inLambda(java.util.List<Integer> l) {
        l.forEach(i -> System.out.printf("%d\n", i));
    }

    String suppressed(int a) {
        @SuppressWarnings("x") String r = String.format("%d\n", a);
        return r;
    }

    String nested(int a) {
        return String.format("%s\n", String.format("%d\n", a));
    }
}

class MyPS extends PrintStream {
    MyPS(OutputStream o) { super(o); }
}

class MyPS2 extends PrintStream {
    MyPS2(OutputStream o) { super(o); }
    @Override public PrintStream printf(String f, Object... a) { print(f); return this; }
}
