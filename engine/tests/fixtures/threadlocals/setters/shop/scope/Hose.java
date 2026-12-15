package shop.scope;

/** Its setter wraps the argument, so a null argument still leaves a value behind: spout is reported. */
public class Hose {
    private static final ThreadLocal<Nozzle> spout = new ThreadLocal<>();

    public static void couple(String size) {
        spout.set(new Nozzle(size));
    }

    static final class Nozzle {
        final String size;

        Nozzle(String size) {
            this.size = size;
        }
    }
}
