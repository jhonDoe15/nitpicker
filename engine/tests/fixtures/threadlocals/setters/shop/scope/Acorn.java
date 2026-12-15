package shop.scope;

/** Cleared through its setter with null by Season, another file: sown is not reported. */
public class Acorn {
    private static final ThreadLocal<Acorn> sown = new ThreadLocal<>();

    public static void sow(Acorn acorn) {
        sown.set(acorn);
    }
}
