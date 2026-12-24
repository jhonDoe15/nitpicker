package stale.pages;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import jakarta.persistence.ManyToOne;

@Entity
public class Page {
    @Id private Long id;
    private String title;
    private String text;
    private String owner;
    @ManyToOne private Author author;
    @ManyToOne private Page parent;

    public String getTitle() {
        return title;
    }

    public String getText() {
        return text;
    }

    public void setTitle(String title) {
        this.title = title;
    }

    public String getOwner() {
        return owner;
    }

    public void setOwner(String owner) {
        this.owner = owner;
    }

    public Author getAuthor() {
        return author;
    }

    public void setParent(Page parent) {
        this.parent = parent;
    }
}
