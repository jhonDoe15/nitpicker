package p.b;

public class Q {
    public static String pub = "%d a\n";
    public String pubInst = "%d b\n";
    static String onlyMethod;
    String instOnlyMethod;
    final String finalCtor;
    String chained;
    String inherited = "%d c\n";

    Q() {
        this("x");
        chained = "%d d\n";
    }

    Q(String s) {
        finalCtor = "%d e\n";
        chained = "%d d\n";
    }

    void set() {
        onlyMethod = "%d f\n";
        instOnlyMethod = "%d g\n";
    }

    String a(int x) { return String.format(pub, x); }
    String b(int x) { return String.format(pubInst, x); }
    String c(int x) { return String.format(onlyMethod, x); }
    String d(int x) { return String.format(instOnlyMethod, x); }
    String e(int x) { return String.format(finalCtor, x); }
    String f(int x) { return String.format(chained, x); }
    String g(int x) { return String.format(R.other, x); }
    String h(int x) { return String.format(new R().otherInst, x); }
    String i(int x) { return String.format(this.inherited, x); }
}
