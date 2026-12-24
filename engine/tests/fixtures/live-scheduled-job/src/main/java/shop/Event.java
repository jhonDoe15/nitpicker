package shop;

import jakarta.persistence.Entity;

@Entity
public class Event {
    private String status = "PENDING";

    public String getStatus() {
        return status;
    }

    public void markSent() {
        status = "SENT";
    }
}
