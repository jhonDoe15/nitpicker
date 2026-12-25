package yard;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import java.sql.Timestamp;
import java.util.Date;
import java.util.List;
import org.hibernate.annotations.CreationTimestamp;
import org.springframework.data.jpa.repository.JpaRepository;

@Entity
public class Washing {
    @Id
    private Long id;
    @CreationTimestamp
    private Timestamp startedAt;

    public interface Washings extends JpaRepository<Washing, Long> {
        List<Washing> findByStartedAtBetween(Date from, Date to);
    }
}
