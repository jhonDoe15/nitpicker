package shop.scope;

/** An instance setter, which a subclass may override so that a null call clears nothing: slot is reported. */
public class Basket {
    private static final ThreadLocal<Basket> slot = new ThreadLocal<>();

    public void fill(Basket basket) {
        slot.set(basket);
    }

    static void empty(Basket basket) {
        basket.fill(null);
    }
}
