package shop.scope;

/** Its setter wraps the argument, so a null argument still leaves a value behind: current is reported. */
public class Session {
    private static final ThreadLocal<Holder> current = new ThreadLocal<>();

    public static void setCurrent(String id) {
        current.set(new Holder(id));
    }

    static final class Holder {
        final String id;

        Holder(String id) {
            this.id = id;
        }
    }
}
