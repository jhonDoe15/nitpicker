package demo;

import java.util.List;
import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.repository.Repository;

public interface OrderRepository extends Repository<Order, Long> {
    @Modifying
    int close(long id);

    List<Order> open();
}
