package office;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.temporal.ChronoUnit;

/** Its columns are set from the clock and hold only days. One has the name of a column that holds moments. */
@Entity
public class Shift {
    @Id
    private Long id;
    private LocalDateTime paidAt;
    private LocalDateTime startedOn;

    public void start() {
        startedOn = LocalDateTime.now().truncatedTo(ChronoUnit.DAYS);
    }

    public void pay() {
        paidAt = LocalDate.now().atStartOfDay();
    }

    public Long getId() {
        return id;
    }

    public LocalDateTime getPaidAt() {
        return paidAt;
    }

    public LocalDateTime getStartedOn() {
        return startedOn;
    }
}
