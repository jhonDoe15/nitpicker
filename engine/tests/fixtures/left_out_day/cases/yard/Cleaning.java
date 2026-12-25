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
    private LocalDateTime plannedFor;

    public void planForNow() {
        plannedFor = LocalDateTime.now();
    }

    public void planForToday() {
        plannedFor = LocalDateTime.now().withHour(0).withMinute(0).withSecond(0).withNano(0);
    }

    public Long getCleanerId() {
        return cleanerId;
    }

    public LocalDateTime getDoneAt() {
        return doneAt;
    }
}
