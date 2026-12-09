package data;

import data.model.Customer;
import data.model.Purchase;
import data.store.CustomerRepository;
import data.store.PurchaseRepository;
import java.util.List;
import org.springframework.graphql.data.method.annotation.SchemaMapping;
import reactor.core.publisher.Flux;
import reactor.core.publisher.Mono;

public class Resolvers {
    private final PurchaseRepository purchases;
    private final CustomerRepository customers;

    public Resolvers(PurchaseRepository purchases, CustomerRepository customers) {
        this.purchases = purchases;
        this.customers = customers;
    }

    @SchemaMapping(typeName = "Customer")
    public List<Purchase> purchases(Customer customer) {
        return purchases.findByCustomer(customer);
    }

    @SchemaMapping(typeName = "Query")
    public List<Customer> customers(String name) {
        return customers.findByName(name);
    }

    @SchemaMapping(typeName = "Account")
    public List<Purchase> accountPurchases(Customer owner) {
        return purchases.findByCustomer(owner);
    }

    public Flux<Customer> lookups(List<String> emails) {
        return Flux.fromIterable(emails).flatMap(email -> Mono.just(customers.findByEmail(email)));
    }

    public Flux<List<Customer>> batched(List<String> emails) {
        return Flux.fromIterable(emails).buffer(50).map(batch -> customers.findByName(batch.get(0)));
    }
}
