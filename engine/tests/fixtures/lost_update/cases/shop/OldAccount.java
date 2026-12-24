package shop;

import javax.persistence.Entity;
import javax.persistence.Id;
import org.springframework.data.annotation.Version;

@Entity
public class OldAccount {
    @Id
    private Long id;
    @Version
    private Integer version;
    private int credits;

    public Long getId() {
        return id;
    }

    public void setId(Long id) {
        this.id = id;
    }

    public int getCredits() {
        return credits;
    }

    public void setCredits(int credits) {
        this.credits = credits;
    }
}
