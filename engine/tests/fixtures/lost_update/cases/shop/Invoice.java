package shop;

import jakarta.persistence.Entity;

@Entity
public class Invoice extends Numbered {
    private int paid;

    public int getPaid() {
        return paid;
    }

    public void setPaid(int paid) {
        this.paid = paid;
    }
}
