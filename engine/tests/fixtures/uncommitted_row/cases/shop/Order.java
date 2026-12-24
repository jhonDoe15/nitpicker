package shop;

import jakarta.persistence.Entity;
import jakarta.persistence.GeneratedValue;
import jakarta.persistence.Id;

@Entity
public class Order {
    @Id
    @GeneratedValue
    private Long id;

    private Long customerId;
    private String note;

    public Order() {}

    Order(Long id, Long customerId, String note) {
        this.id = id;
        this.customerId = customerId;
        this.note = note;
    }

    static Order of(String note) {
        Order order = new Order();
        order.setNote(note);
        return order;
    }

    static Builder builder() {
        return new Builder();
    }

    Builder toBuilder() {
        return new Builder().id(id).customerId(customerId).note(note);
    }

    public Long getId() {
        return id;
    }

    public void setId(Long id) {
        this.id = id;
    }

    public Long getCustomerId() {
        return customerId;
    }

    public void setNote(String note) {
        this.note = note;
    }

    static class Builder {
        private Long id;
        private Long customerId;
        private String note;

        Builder id(Long id) {
            this.id = id;
            return this;
        }

        Builder customerId(Long customerId) {
            this.customerId = customerId;
            return this;
        }

        Builder note(String note) {
            this.note = note;
            return this;
        }

        Order build() {
            return new Order(id, customerId, note);
        }
    }
}
