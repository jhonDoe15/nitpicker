package rows;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;

@Entity
public class Meter {
    @Id
    public Long id;

    public int coins;
    public int total;
    public int free;
    public int lastScannedBlock;
}
