package p;

import jakarta.persistence.Entity;
import jakarta.persistence.FetchType;
import jakarta.persistence.Id;
import jakarta.persistence.ManyToOne;
import jakarta.persistence.OneToOne;

@Entity
public class Burrow {
    @Id
    Long id;
    @OneToOne(mappedBy = "burrow", fetch = FetchType.LAZY)
    Lantern lantern;
    @OneToOne(mappedBy = "burrow")
    Kettle kettle;
    @OneToOne(fetch = FetchType.LAZY)
    Doormat doormat;
    @ManyToOne(fetch = FetchType.LAZY)
    Hillside hillside;
    @OneToOne
    Chimney chimney;
}
