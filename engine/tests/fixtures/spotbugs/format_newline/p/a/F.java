package p.a;

import java.io.PrintStream;
import java.io.PrintWriter;
import java.util.Formatter;
import java.util.Locale;

public class F {
    static final String CONST = "%d items";

    String newline(int a) {
        return String.format("value %d\n", a);
    }

    String badArgument(String s) {
        return String.format("%d", s);
    }

    String badConversion(double d) {
        return String.format("%d", d);
    }

    String fromArray(int[] values) {
        return String.format("%s", values);
    }

    String toBoolean(String s) {
        return String.format("%b", s);
    }

    String extra(int a, int b) {
        return String.format("%d", a, b);
    }

    String messageFormat(int a) {
        return String.format("value {0}", a);
    }

    String illegal(int a) {
        return String.format("%q", a);
    }

    String missing(int a) {
        return String.format("%d %d", a);
    }

    String noPrevious(int a) {
        return String.format("%<d", a);
    }

    String fine(int a, String s) {
        return String.format("%d %s%n", a, s);
    }

    String constant(String s) {
        return String.format(CONST, s);
    }

    String local(String s) {
        String f = "%d";
        return String.format(f, s);
    }

    String locale(String s) {
        return String.format(Locale.ROOT, "%d", s);
    }

    void printf(PrintStream out, String s) {
        out.printf("%d", s);
    }

    void format(PrintStream out, String s) {
        out.format("%d", s);
    }

    void writer(PrintWriter out, String s) {
        out.printf("%d", s);
    }

    void formatter(Formatter out, String s) {
        out.format("%d", s);
    }

    String formatted(String s) {
        return "%d".formatted(s);
    }

    void system(String s) {
        System.out.printf("%d%n", s);
    }

    String passedArray(Object[] args) {
        return String.format("%d %d", args);
    }

    String noArgs() {
        return String.format("%d");
    }

    String percent() {
        return String.format("100%");
    }

    String twoNewlines(int a) {
        return String.format("a\nb %d\n", a);
    }

    String widthBool(Integer i) {
        return String.format("%5b", i);
    }

    String boxedInt(Integer i, Long l, Short s, Byte b) {
        return String.format("%d %d %d %d", i, l, s, b);
    }

    String chars(char c, int i, String s) {
        return String.format("%c %c %c", c, i, s);
    }

    String floats(float f, int i) {
        return String.format("%f %f", f, i);
    }

    String hex(long l, double d) {
        return String.format("%x %x", l, d);
    }

    String indexed(int a) {
        return String.format("%2$d", a);
    }

    String objectArg(Object o) {
        return String.format("%d", o);
    }

    String dates(java.util.Date d, String s) {
        return String.format("%tY %tY", d, s);
    }

    String concat(int a) {
        return String.format("x" + "%d\n", a);
    }
}
