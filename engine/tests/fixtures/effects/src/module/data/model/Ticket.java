package data.model;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;

@Entity
public class Ticket {
    @Id
    private Long id;
    private String title;
    private boolean deleted;

    public String getTitle() {
        return title;
    }

    public boolean isDeleted() {
        return deleted;
    }
}
