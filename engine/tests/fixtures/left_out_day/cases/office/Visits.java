package office;

import java.time.LocalDateTime;
import java.util.List;
import org.springframework.data.mongodb.repository.MongoRepository;

public interface Visits extends MongoRepository<Visit, String> {
    /** MongoDB leaves both ends of a derived {@code Between} out. */
    List<Visit> findByStartedAtBetween(LocalDateTime from, LocalDateTime to);

    List<Visit> findByStartedAtGreaterThanEqualAndStartedAtLessThanEqual(LocalDateTime from, LocalDateTime to);
}
