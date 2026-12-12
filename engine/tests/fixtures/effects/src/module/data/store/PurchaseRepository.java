package data.store;

import data.model.Customer;
import data.model.Purchase;
import java.util.List;
import org.springframework.data.repository.CrudRepository;

public interface PurchaseRepository extends CrudRepository<Purchase, Long> {
    List<Purchase> findByCustomer(Customer customer);

    List<Purchase> findByStatus(String status);
}
