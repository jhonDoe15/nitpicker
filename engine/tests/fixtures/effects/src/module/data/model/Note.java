package data.model;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;

@Entity
public class Note {
    @Id
    private Long id;
    private String text;

    public String getText() {
        return text;
    }
}
