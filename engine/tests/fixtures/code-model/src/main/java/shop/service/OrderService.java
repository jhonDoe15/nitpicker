package shop.service;

import java.util.List;
import shop.model.Order;

public interface OrderService {
    Order find(long id);

    List<Order> findByCustomer(String customer, int limit);

    void save(Order order);

    void delete(long id);

    void update(long id, Order order);

    int count(String customer);
}
