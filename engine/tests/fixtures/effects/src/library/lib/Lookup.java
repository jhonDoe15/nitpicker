package lib;

import java.util.ArrayList;
import java.util.List;

public class Lookup {
    private final OrderRepository orders;

    public Lookup(OrderRepository orders) {
        this.orders = orders;
    }

    public Order load(long id) {
        return check(orders.findById(id));
    }

    public List<Order> loadAll(List<Long> ids) {
        List<Order> found = new ArrayList<>();
        for (Long id : ids) {
            found.add(orders.findById(id));
        }
        return found;
    }

    private Order check(Order order) {
        if (order == null) {
            throw new IllegalStateException("missing");
        }
        return order;
    }
}
