package lib;

import jakarta.persistence.GeneratedValue;
import jakarta.persistence.Id;

public class Numbered {
    @Id @GeneratedValue private Long id;

    public Long getId() {
        return id;
    }

    public void setId(Long id) {
        this.id = id;
    }
}
