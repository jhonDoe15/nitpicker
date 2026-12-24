package stale.pages;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;

@Entity
public class Line {
    @Id private Long order;
    @Id private Long product;
    private int amount;

    public int getAmount() {
        return amount;
    }
}
