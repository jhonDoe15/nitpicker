package data;

import data.model.Customer;
import data.model.Note;
import data.store.CustomerRepository;
import java.util.ArrayList;
import java.util.List;

public class Customers {
    private final CustomerRepository customers;

    public Customers(CustomerRepository customers) {
        this.customers = customers;
    }

    public int purchasesPerCustomer(String name) {
        int total = 0;
        for (Customer customer : customers.findByName(name)) {
            total += customer.getPurchases().size();
        }
        return total;
    }

    public int fetchedPurchases() {
        int total = 0;
        for (Customer customer : customers.findWithPurchases()) {
            total += customer.getPurchases().size();
        }
        return total;
    }

    public List<String> notes(String name) {
        List<String> texts = new ArrayList<>();
        for (Customer customer : customers.findByName(name)) {
            for (Note note : customer.getNotes()) {
                texts.add(note.getText());
            }
        }
        return texts;
    }

    public void rename(String name, String email) {
        List<Customer> found = customers.findByName(name);
        for (Customer customer : found) {
            customer.setEmail(email);
        }
        customers.saveAll(found);
    }

    public void renameAndLog(String name, String email) {
        List<Customer> found = customers.findByName(name);
        for (Customer customer : found) {
            customer.setEmail(email);
            System.out.println(customer.getName());
        }
        customers.saveAll(found);
    }

    public void removeAll(String name) {
        for (Customer customer : customers.findByName(name)) {
            customers.delete(customer);
        }
    }

    public List<String> emails(String name) {
        return customers.findByName(name).stream().map(Customer::getEmail).toList();
    }

    public List<String> labels(String name) {
        return customers.findByName(name).stream().map(customer -> customer.getEmail() + customer.getName()).toList();
    }

    public boolean known(String email) {
        return customers.countByEmail(email) > 0;
    }

    public boolean registered(String email) {
        return customers.findByEmail(email) != null;
    }

    public long countPlusOne(String email) {
        return customers.countByEmail(email) + 1;
    }
}
