package demo;

import java.util.List;

public class Updates {
    private final OrderRepository orders;

    public Updates(OrderRepository orders) {
        this.orders = orders;
    }

    public int closeFirst(List<Order> rows) {
        for (Order row : rows) {
            if (row.stale()) {
                return orders.close(row.id);
            }
        }
        return 0;
    }

    public void closeAll(List<Order> rows) {
        for (Order row : rows) {
            orders.close(row.id); // reported
        }
    }
}
