package stale;

import jakarta.persistence.Column;
import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import jakarta.persistence.Table;

@Entity
@Table(name = "notes")
public class Note {
    @Id private Long id;
    private String title;
    private String owner;
    private int votes;
    private boolean open;

    @Column(name = "state_code")
    private String state;

    public Long getId() {
        return id;
    }

    public String getTitle() {
        return title;
    }

    public void setTitle(String title) {
        this.title = title;
    }

    public String getOwner() {
        return owner;
    }

    public int getVotes() {
        return votes;
    }

    public String getState() {
        return state;
    }

    public boolean isOpen() {
        return open;
    }

    public void rename(String next) {
        this.title = next.trim();
    }
}
