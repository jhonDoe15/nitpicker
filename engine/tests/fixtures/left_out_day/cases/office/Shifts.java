package office;

import java.time.LocalDateTime;
import java.util.List;
import org.springframework.data.jpa.repository.JpaRepository;

public interface Shifts extends JpaRepository<Shift, Long> {
    List<Shift> findByPaidAtBetween(LocalDateTime from, LocalDateTime to);

    List<Shift> findByStartedOnBetween(LocalDateTime from, LocalDateTime to);
}
