package shop.scope;

/** Its setter gives null on a test other than a null check, so null may not clear it: brim is reported. */
public class Pail {
    private static final ThreadLocal<String> brim = new ThreadLocal<>();

    public static void pour(String water) {
        brim.set(water.isEmpty() ? null : water);
    }
}
