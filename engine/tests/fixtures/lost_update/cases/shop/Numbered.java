package shop;

import jakarta.persistence.Id;
import jakarta.persistence.MappedSuperclass;
import jakarta.persistence.Version;

@MappedSuperclass
public abstract class Numbered {
    @Id
    private Long id;
    @Version
    private Integer version;
}
