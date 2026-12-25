package office;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.List;
import org.springframework.stereotype.Service;

@Service
public class PathService {
    private final Payments payments;

    public PathService(Payments payments) {
        this.payments = payments;
    }

    public List<Payment> inside(LocalDateTime start, LocalDateTime end) {
        return payments.findByPaidAtBetween(start, end);
    }

    public List<Payment> days(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Payment> fromTwoPages(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay()); // reported
    }
}
