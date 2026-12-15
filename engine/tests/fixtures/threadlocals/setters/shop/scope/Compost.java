package shop.scope;

/** Its setter gives null back when given null, and Season calls it with null: scraps is not reported. */
public class Compost {
    private static final ThreadLocal<String> scraps = new ThreadLocal<>();

    public static void mulch(String layer) {
        scraps.set(layer == null ? null : layer.strip());
    }
}
