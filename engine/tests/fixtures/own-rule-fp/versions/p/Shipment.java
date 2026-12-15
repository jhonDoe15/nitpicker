package p;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import jakarta.persistence.Table;

@Entity
@Table(name = "sys")
public class Shipment {
    @Id
    Long id;
    String state;
}
