package shop.scope;

/** An instance setter, which a subclass may override so that a null call clears nothing: grip is reported. */
public class Trowel {
    private static final ThreadLocal<Trowel> grip = new ThreadLocal<>();

    public void wield(Trowel trowel) {
        grip.set(trowel);
    }

    static void shelve(Trowel trowel) {
        trowel.wield(null);
    }
}
