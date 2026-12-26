package rows;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import jakarta.persistence.LockModeType;
import java.util.Optional;
import org.hibernate.annotations.Immutable;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Lock;

public interface Gates extends JpaRepository<Gate, Long> {
    @Lock(LockModeType.PESSIMISTIC_WRITE)
    Optional<Gate> findByName(String name);
}

@Entity
class Gate {
    @Id
    Long id;

    String name;
}

@Entity
@Immutable
class Fixed {
    @Id
    Long id;

    int coins;
}

interface Fixes extends JpaRepository<Fixed, Long> {}
