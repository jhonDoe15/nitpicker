package shop.web;

import shop.model.Order;
import shop.service.OrderService;

@RestController
public class OrderController {
    private final OrderService orders;

    public OrderController(OrderService orders) {
        this.orders = orders;
    }

    @GetMapping("/orders/{id}")
    public Order find(long id) {
        return orders.find(id);
    }

    @PostMapping("/orders")
    public void save(Order order) {
        orders.save(order);
    }

    @DeleteMapping("/orders/{id}")
    public void delete(long id) {
        orders.delete(id);
    }

    @PutMapping("/orders/{id}")
    public void update(long id, Order order) {
        orders.update(id, order);
    }

    @GetMapping("/orders/count")
    public int count(String customer) {
        return orders.count(customer);
    }
}
