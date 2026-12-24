package shop;

import org.springframework.data.repository.CrudRepository;

public interface Customers extends CrudRepository<Customer, Long> {}
