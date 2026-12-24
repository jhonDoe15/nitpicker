package shop;

import java.util.List;
import java.util.Optional;
import org.springframework.data.repository.CrudRepository;

public interface Orders extends CrudRepository<Order, Long> {
    Optional<Order> findByIdAndCustomerId(Long id, Long customerId);

    Optional<Order> findByCustomerIdAndId(Long customerId, Long id);

    List<Order> findByIdNot(Long id);

    List<Order> findByCustomerId(Long id);
}
