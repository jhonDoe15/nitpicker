package shop;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import java.math.BigDecimal;
import java.time.Instant;
import java.time.LocalDateTime;

@Entity
public class Order {
    @Id
    private Long id;
    private Instant placedAt = Instant.now();
    private LocalDateTime deliverOn;
    private BigDecimal total;

    public Long getId() {
        return id;
    }

    public Instant getPlacedAt() {
        return placedAt;
    }

    public LocalDateTime getDeliverOn() {
        return deliverOn;
    }

    public void setDeliverOn(LocalDateTime deliverOn) {
        this.deliverOn = deliverOn;
    }

    public BigDecimal getTotal() {
        return total;
    }
}
