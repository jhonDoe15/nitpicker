package data.store;

import data.model.Customer;
import java.util.List;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.CrudRepository;

public interface CustomerRepository extends CrudRepository<Customer, Long> {
    List<Customer> findByName(String name);

    @Query("select c from Customer c join fetch c.purchases")
    List<Customer> findWithPurchases();

    Customer findByEmail(String email);

    long countByEmail(String email);

    void delete(Customer customer);
}
