package p;

import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.BiPredicate;
import java.util.function.Predicate;

public class Names<T> {
    public static final int GOOD = 1, bad = 2;
    static final int alsoBad = 1;
    private static final int log = 1;
    public final int Final = 1;
    static int Stat;
    int Plain, _x, m_value, _name;
    boolean isB;
    int isC, hasD, hasd, has;
    Boolean isE;
    AtomicBoolean canF;
    Predicate<String> willG;
    BiPredicate<String, String> willH;
    List<String> shouldI;
    boolean[] isJ;
    int isK[];
    Unknown isL;
    unknown.pkg.Predicate isM;

    interface Consts {
        int lower = 1;
        String UPPER = "";
    }

    enum Color {
        RED, green, Blue {
            int Inner;
        };
        int R;
    }

    void toX() { }
    void to() { }
    void TOX() { }
    void toString2() { }
    void addToList() { }
    void convertAs() { }
    void convertAsync() { }
    void asList() { }
    void as2() { }
    void to_x() { }
    void to$x() { }
    void getThing() { }
    void get() { }
    int isThing() { return 1; }
    boolean isOk() { return true; }
    Boolean hasOk() { return true; }
    List<? extends Number> hasList() { return null; }
    int[] canArray()[] { return null; }
    <Q> Q willQ() { return null; }
    String setA(String a) { return a; }
    Names setB(String a) { return this; }
    Names<T> setC(String a) { return this; }
    Names<String> setD(String a) { return null; }
    p.Names<T> setE(String a) { return this; }
    void setF(String a) { }
    @Override public String toString() { return ""; }
    @Deprecated void toDeprecated() { }

    static class In {
        In setIn() { return this; }
        Names.In setIn2() { return this; }
        Names setIn3() { return null; }
    }

    void locals() {
        int isLocal = 1;
        var isVar = 2;
        final boolean hasX = true, hasY = false;
        int isP = 1, isQ = 2;
        for (int isLoop : new int[0]) { }
        for (int isI = 0; isI < 1; isI++) { }
        java.util.function.Function<Integer, Integer> f = (Integer isLambda) -> isLambda;
        Object o = new Object() { Object setZ() { return this; } int isAnon; };
    }
}
