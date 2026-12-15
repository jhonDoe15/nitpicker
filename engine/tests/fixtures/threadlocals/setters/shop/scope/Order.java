package shop.scope;

/** Cleared through its setter with null by RequestScope, another file: current is not reported. */
public class Order {
    private static final ThreadLocal<Order> current = new ThreadLocal<>();

    public static Order current() {
        return current.get();
    }

    public static void setCurrent(Order order) {
        current.set(order);
    }
}
