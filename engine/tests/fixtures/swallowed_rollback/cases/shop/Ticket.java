package shop;

import jakarta.persistence.Column;
import jakarta.persistence.Entity;
import jakarta.persistence.GeneratedValue;
import jakarta.persistence.GenerationType;
import jakarta.persistence.Id;

/** Its id comes from a sequence, so {@code save} inserts nothing before the commit. */
@Entity
public class Ticket {
    @Id
    @GeneratedValue(strategy = GenerationType.SEQUENCE)
    private Long id;

    @Column(unique = true)
    private String code;

    protected Ticket() {}

    public Ticket(String code) {
        this.code = code;
    }

    public String getCode() {
        return code;
    }
}
