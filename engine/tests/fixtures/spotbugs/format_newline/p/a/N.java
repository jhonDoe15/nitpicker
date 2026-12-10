package p.a;

import java.io.PrintStream;
import java.io.PrintWriter;
import java.util.Formatter;
import java.util.Locale;

public class N {
    static final String CONST = "%d items\n";
    static String nonFinal = "%d items\n";
    final String instanceConst = "%d x\n";

    String afterCrash(int a) {
        String x = String.format("%d", a);
        return x + String.format("v %d\n", a);
    }

    String twoCalls(int a) {
        String x = String.format("one %d\n", a);
        return x + String.format("two %d\n", a);
    }

    String noArgs() {
        return String.format("hello\n");
    }

    String noSpec(int a) {
        return String.format("hello\n", a);
    }

    String badArgs(String s) {
        return String.format("%d\n", s);
    }

    String constant(int a) {
        return String.format(CONST, a);
    }

    String nonFinal(int a) {
        return String.format(nonFinal, a);
    }

    String instanceConst(int a) {
        return String.format(instanceConst, a);
    }

    String local(int a) {
        String f = "%d\n";
        return String.format(f, a);
    }

    String locale(int a) {
        return String.format(Locale.ROOT, "%d\n", a);
    }

    void printf(PrintStream out, int a) {
        out.printf("%d\n", a);
    }

    void printfLocale(PrintStream out, int a) {
        out.printf(Locale.ROOT, "%d\n", a);
    }

    void format(PrintStream out, int a) {
        out.format("%d\n", a);
    }

    void writer(PrintWriter out, int a) {
        out.printf("%d\n", a);
    }

    void writerFormat(PrintWriter out, int a) {
        out.format("%d\n", a);
    }

    void formatter(Formatter out, int a) {
        out.format("%d\n", a);
    }

    void formatterLocale(Formatter out, int a) {
        out.format(Locale.ROOT, "%d\n", a);
    }

    String formatted(int a) {
        return "%d\n".formatted(a);
    }

    void system(int a) {
        System.out.printf("%d\n", a);
    }

    void systemErr(int a) {
        System.err.format("%d\n", a);
    }

    void console(int a) {
        System.console().printf("%d\n", a);
    }

    void consoleFormat(int a) {
        System.console().format("%d\n", a);
    }

    String crlf(int a) {
        return String.format("%d\r\n", a);
    }

    String cr(int a) {
        return String.format("%d\r", a);
    }

    String both(int a) {
        return String.format("%d%n\n", a);
    }

    String escaped(int a) {
        return String.format("%d\\n", a);
    }

    String percentN(int a) {
        return String.format("%d%%\n", a);
    }

    String multiline(int a) {
        return String.format(
            "%d\n",
            a);
    }

    String multiline2(int a) {
        return String
            .format("%d\n",
                a);
    }

    String passedArray(Object[] args) {
        return String.format("%d\n", args);
    }

    String nullArray() {
        return String.format("%d\n", (Object[]) null);
    }

    Runnable lambda(int a) {
        return () -> System.out.printf("%d\n", a);
    }

    Object anon(int a) {
        return new Object() {
            public String toString() {
                return String.format("%d\n", a);
            }
        };
    }

    static {
        System.out.printf("static %d\n", 1);
    }

    N() {
        System.out.printf("ctor %d\n", 1);
    }

    class Inner {
        String f(int a) {
            return String.format("in %d\n", a);
        }
    }

    String ternary(int a, boolean b) {
        return String.format(b ? "%d\n" : "%d", a);
    }

    String textBlock(int a) {
        return String.format("""
            %d
            """, a);
    }

    String msgFormat(int a) {
        return java.text.MessageFormat.format("{0}\n", a);
    }

    void stringBuilder(int a) {
        new Formatter(new StringBuilder()).format("%d\n", a);
    }

    String valueOf(int a) {
        return String.format(String.valueOf("%d\n"), a);
    }
}
