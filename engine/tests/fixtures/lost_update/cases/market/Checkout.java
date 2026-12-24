package market;

import java.math.BigDecimal;
import java.util.Map;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
@Transactional
public class Checkout {
    private final Products products;
    private final Customers customers;

    public Checkout(Products products, Customers customers) {
        this.products = products;
        this.customers = customers;
    }

    public BigDecimal buy(Long customerId, Map<Long, Integer> basket) {
        Customer customer = customers.findById(customerId).orElseThrow();
        BigDecimal total = BigDecimal.ZERO;
        for (Map.Entry<Long, Integer> line : basket.entrySet()) {
            Product product = products.findById(line.getKey()).orElseThrow();
            product.sell(line.getValue()); // reported
            total = total.add(product.getPrice().multiply(BigDecimal.valueOf(line.getValue())));
        }
        pay(customer, total);
        return total;
    }

    public BigDecimal buyLocked(Long productId, int count) {
        Product product = products.findForSale(productId).orElseThrow();
        product.sell(count);
        return product.getPrice().multiply(BigDecimal.valueOf(count));
    }

    public void cancel(Long productId, int count) {
        products.restock(productId, count);
    }

    public void discount(Long productId, BigDecimal percent) {
        Product product = products.findById(productId).orElseThrow();
        product.setPrice(product.getPrice().subtract(product.getPrice().multiply(percent)));
    }

    private void pay(Customer customer, BigDecimal total) {
        if (customer.getWallet().compareTo(total) < 0) {
            throw new IllegalStateException("Not enough money");
        }
        customer.setWallet(customer.getWallet().subtract(total)); // reported
    }
}
