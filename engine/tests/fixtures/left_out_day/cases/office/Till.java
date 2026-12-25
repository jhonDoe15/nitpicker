package office;

import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;

/** Shows what each column holds: a moment, only a day, sometimes one and sometimes the other, or nothing certain. */
public class Till {
    private final Payments payments;

    public Till(Payments payments) {
        this.payments = payments;
    }

    public void book(Payment payment) {
        payment.setBookedAt(Instant.now());
        payments.save(payment);
    }

    public void bill(Payment payment, LocalDate due) {
        payment.setDueAt(due.atStartOfDay());
        payments.save(payment);
    }

    public void close(Payment payment) {
        payment.setClosedAt(LocalDateTime.now());
        payments.save(payment);
    }

    public void closeOn(Payment payment, LocalDate day) {
        payment.setClosedAt(day.atStartOfDay());
        payments.save(payment);
    }

    public void meet(Payment payment, LocalDateTime start) {
        payment.setMeetingAt(start);
        payments.save(payment);
    }
}
