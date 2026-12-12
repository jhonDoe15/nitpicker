package p.a;

import java.io.Console;
import java.util.Locale;

public class M {
    static String twice = "%d a\n";
    static String later;
    private static String priv = "%d b\n";
    String inst = "%d c\n";
    static final String NOTCONST = new String("%d d\n");
    static String assignedInMethod = "%d e\n";

    static {
        later = "%d f\n";
        twice = "%d g\n";
    }

    void setIt() {
        assignedInMethod = "x";
    }

    void console(Console c, int a) {
        c.printf("%d\n", a);
    }

    void consoleFormat(Console c, int a) {
        c.format("%d\n", a);
    }

    String twice(int a) {
        return String.format(twice, a);
    }

    String later(int a) {
        return String.format(later, a);
    }

    String priv(int a) {
        return String.format(priv, a);
    }

    String inst(int a) {
        return String.format(inst, a);
    }

    String notConst(int a) {
        return String.format(NOTCONST, a);
    }

    String assigned(int a) {
        return String.format(assignedInMethod, a);
    }

    String other(int a) {
        return String.format(O.FMT, a);
    }

    String otherNonFinal(int a) {
        return String.format(O.fmt, a);
    }

    void own(Own o, int a) {
        o.printf("%d\n", a);
        o.format("%d\n", a);
        o.log("%d\n", a);
        o.format(Locale.ROOT, "%d\n", a);
    }

    String reassigned(int a, boolean b) {
        String f = "%d\n";
        if (b) {
            f = "%d";
        }
        return String.format(f, a);
    }

    String branch(int a, boolean b) {
        String f;
        if (b) {
            f = "%d\n";
        } else {
            f = "%d\n";
        }
        return String.format(f, a);
    }

    String param(String f, int a) {
        return String.format(f, a);
    }

    String sameLine(int a) {
        return String.format("%d\n", a) + String.format("%d\n", a);
    }

    String sameLineDiff(int a) {
        return String.format("%d x\n", a) + String.format("%d\n", a);
    }

    String loop(int a) {
        String s = "";
        for (int i = 0; i < a; i++) {
            s += String.format("%d\n", i);
        }
        return s;
    }

    String concatVar(int a, String x) {
        return String.format("%d\n" + x, a);
    }

    String concatVar2(int a, String x) {
        return String.format(x + "%d\n", a);
    }

    String intern(int a) {
        return String.format("%d\n".intern(), a);
    }

    String formattedLocal(int a) {
        String f = "%d\n";
        return f.formatted(a);
    }

    String formattedNoArgs() {
        return "x\n".formatted();
    }

    String bigArgs(int a) {
        return String.format("%d %d %d %d %d %d %d\n", a, a, a, a, a, a, a);
    }

    String unicode(int a) {
        return String.format("%d\012", a);
    }

    String sbFormat(StringBuilder sb, int a) {
        return new java.util.Formatter(sb).format("%d\n", a).toString();
    }
}

class O {
    static final String FMT = "%d o\n";
    static String fmt = "%d p\n";
}

class Own {
    void printf(String f, Object... args) {}
    void format(String f, Object... args) {}
    void log(String f, Object... args) {}
    void format(Locale l, String f, Object... args) {}
}
