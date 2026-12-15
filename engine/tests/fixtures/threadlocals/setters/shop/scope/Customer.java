package shop.scope;

/** Its setter is only ever called with a customer, never with null: current is reported. */
public class Customer {
    private static final ThreadLocal<Customer> current = new ThreadLocal<>();

    public static void setCurrent(Customer customer) {
        current.set(customer);
    }
}
