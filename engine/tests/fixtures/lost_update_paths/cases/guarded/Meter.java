package guarded;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;

@Entity
public class Meter {
    @Id
    public Long id;

    public int coins;
}
