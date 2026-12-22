package shop.api;

import java.util.List;
import shop.model.Order;
import shop.store.MemoryOrderStore;
import shop.store.OrderStore;

public final class Shop {
    private static final OrderStore STORE = new MemoryOrderStore();

    private Shop() {
    }

    public static List<Order> orders(String customer) {
        return orders(customer, 50);
    }

    public static List<Order> orders(String customer, int limit) {
        return STORE.findByCustomer(customer, limit);
    }

    public static Order order(long id) {
        return STORE.find(id);
    }

    public static Order place(long id, String customer, long total) {
        Order order = new Order(id, customer, total);
        STORE.save(order);
        return order;
    }

    public static void cancel(long id) {
        Order order = STORE.find(id);
        if (order.total() > 1000) {
            throw new IllegalStateException("large orders are cancelled by hand");
        }
        STORE.delete(id);
    }
}
