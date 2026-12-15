package p;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import jakarta.persistence.Table;

@Entity
@Table(name = "ledger", schema = "billing")
public class Ledger {
    @Id
    Long id;
    long balance;
}
