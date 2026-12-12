package p.b;

public class K {
    static String same = "%d a\n";
    static String withNull = "%d b\n";
    String ctorOther = "%d c\n";
    String ctorParam = "%d d\n";
    String twoCtors;
    String oneCtor;
    String unassigned;
    static String setElsewhere = "%d e\n";
    static String setElsewhereSame = "%d f\n";
    volatile String vol = "%d g\n";
    static String viaLocal;
    static String concatStatic = "a" + "%d h\n";

    static {
        same = "%d a\n";
        String l = "%d i\n";
        viaLocal = l;
    }

    K() {
        ctorOther = "%d j\n";
        twoCtors = "%d k\n";
        oneCtor = "%d l\n";
    }

    K(String p) {
        ctorParam = p;
        twoCtors = "%d k\n";
    }

    void clear() {
        withNull = null;
    }

    String a(int x) { return String.format(same, x); }
    String b(int x) { return String.format(withNull, x); }
    String c(int x) { return String.format(ctorOther, x); }
    String d(int x) { return String.format(ctorParam, x); }
    String e(int x) { return String.format(twoCtors, x); }
    String f(int x) { return String.format(oneCtor, x); }
    String g(int x) { return String.format(setElsewhere, x); }
    String h(int x) { return String.format(setElsewhereSame, x); }
    String i(int x) { return String.format(vol, x); }
    String j(int x) { return String.format(viaLocal, x); }
    String k(int x) { return String.format(concatStatic, x); }

    String sameStringTwoLines(int x) {
        String s = String.format("%d\n", x);
        return s + String.format("%d\n", x);
    }

    String otherInstance(K o, int x) {
        return String.format(o.oneCtor, x);
    }
}

class L {
    void set() {
        K.setElsewhere = "%d other\n";
        K.setElsewhereSame = "%d f\n";
    }
}
