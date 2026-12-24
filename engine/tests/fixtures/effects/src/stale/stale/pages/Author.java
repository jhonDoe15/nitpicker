package stale.pages;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;

@Entity
public class Author {
    @Id private Long id;
    private String title;

    public String getTitle() {
        return title;
    }
}
