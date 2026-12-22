package shop.service;

import java.util.List;
import shop.model.Order;
import shop.store.OrderStore;

public class OrderServiceImpl implements OrderService {
    private final OrderStore store;

    public OrderServiceImpl(OrderStore store) {
        this.store = store;
    }

    @Override
    public Order find(long id) {
        return store.find(id);
    }

    @Override
    public List<Order> findByCustomer(String customer, int limit) {
        return store.findByCustomer(customer, limit);
    }

    @Override
    public void save(Order order) {
        store.save(order);
    }

    @Override
    public void delete(long id) {
        store.delete(id);
    }

    @Override
    public void update(long id, Order order) {
        store.update(id, order);
    }

    @Override
    public int count(String customer) {
        return store.findByCustomer(customer, Integer.MAX_VALUE).size();
    }
}
