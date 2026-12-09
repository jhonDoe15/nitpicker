package data.model;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import jakarta.persistence.OneToMany;
import java.util.List;
import org.hibernate.annotations.BatchSize;

@Entity
public class Customer {
    @Id
    private Long id;
    private String name;
    private String email;
    @OneToMany(mappedBy = "customer")
    private List<Purchase> purchases;
    @OneToMany
    @BatchSize(size = 20)
    private List<Note> notes;

    public Long getId() {
        return id;
    }

    public String getName() {
        return name;
    }

    public void setName(String name) {
        this.name = name;
    }

    public String getEmail() {
        return email;
    }

    public void setEmail(String email) {
        this.email = email;
    }

    public List<Purchase> getPurchases() {
        return purchases;
    }

    public List<Note> getNotes() {
        return notes;
    }
}
