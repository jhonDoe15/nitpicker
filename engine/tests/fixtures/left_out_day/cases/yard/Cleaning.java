package yard;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import java.time.LocalDateTime;
import org.hibernate.annotations.CreationTimestamp;

@Entity
public class Cleaning {
    @Id
    private Long id;
    private Long cleanerId;
    @CreationTimestamp
    private LocalDateTime doneAt;

    public Long getCleanerId() {
        return cleanerId;
    }

    public LocalDateTime getDoneAt() {
        return doneAt;
    }
}
