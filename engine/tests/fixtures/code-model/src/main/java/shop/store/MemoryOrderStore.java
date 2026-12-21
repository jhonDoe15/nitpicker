package shop.store;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import shop.model.Order;

public class MemoryOrderStore implements OrderStore {
    private final Map<Long, Order> orders = new LinkedHashMap<>();

    @Override
    public Order find(long id) {
        Order order = orders.get(id);
        if (order == null) {
            throw new IllegalArgumentException("no order " + id);
        }
        return order;
    }

    @Override
    public List<Order> findByCustomer(String customer, int limit) {
        List<Order> found = new ArrayList<>();
        for (Order order : orders.values()) {
            if (found.size() == limit) {
                break;
            }
            if (order.customer().equals(customer)) {
                found.add(order);
            }
        }
        return found;
    }

    @Override
    public void save(Order order) {
        if (order.total() < 0) {
            throw new IllegalArgumentException("negative total");
        }
        orders.put(order.id(), order);
    }

    @Override
    public void update(long id, Order order) {
        delete(id);
        save(order);
    }

    @Override
    public void delete(long id) {
        if (orders.remove(id) == null) {
            throw new IllegalArgumentException("no order " + id);
        }
    }
}
