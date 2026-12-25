package market;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import java.math.BigDecimal;

@Entity
public class Product {
    @Id
    private Long id;
    private int stock;
    private int sold;
    private BigDecimal price;

    public Long getId() {
        return id;
    }

    public int getStock() {
        return stock;
    }

    public BigDecimal getPrice() {
        return price;
    }

    public void setPrice(BigDecimal price) {
        this.price = price;
    }

    public void sell(int count) {
        if (stock < count) {
            throw new IllegalStateException("Sold out");
        }
        stock -= count;
        sold += count;
    }
}
