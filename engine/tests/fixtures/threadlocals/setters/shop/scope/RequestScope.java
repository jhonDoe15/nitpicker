package shop.scope;

/** Runs at the start and at the end of every request: resets the per-request values through their setters. */
final class RequestScope {
    private RequestScope() {
    }

    static void begin(Order order, Customer customer) {
        reset();
        Order.setCurrent(order);
        Customer.setCurrent(customer);
        Session.setCurrent("anonymous");
        Values.put("origin", "web");
    }

    static void reset() {
        Order.setCurrent(null);
        Session.setCurrent(null);
    }
}
