package market;

import java.math.BigDecimal;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Logins {
    private static final int MOST_FAILURES = 5;

    private final Customers customers;

    public Logins(Customers customers) {
        this.customers = customers;
    }

    public boolean isLocked(String mail) {
        return customers.findByMail(mail).map(Customer::getFailedLogins).orElse(0) >= MOST_FAILURES;
    }

    public void failed(String mail) {
        customers.findByMail(mail).ifPresent(customer -> {
            customer.setFailedLogins(customer.getFailedLogins() + 1); // reported
            customers.save(customer);
        });
    }

    @Transactional
    public void succeeded(String mail) {
        customers.findByMail(mail).ifPresent(customer -> customer.setFailedLogins(0));
    }

    @Transactional
    public Customer register(Customer customer, BigDecimal gift) {
        customer.setWallet(gift);
        return customers.save(customer);
    }

    @Transactional
    public void changeMail(Long id, String mail) {
        customers.findById(id).orElseThrow().setMail(mail);
    }
}
