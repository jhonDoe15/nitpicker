package shop.scope;

/** Its setter is only ever called with a rake, never with null: clasped is reported. */
public class Rake {
    private static final ThreadLocal<Rake> clasped = new ThreadLocal<>();

    public static void clasp(Rake rake) {
        clasped.set(rake);
    }
}
