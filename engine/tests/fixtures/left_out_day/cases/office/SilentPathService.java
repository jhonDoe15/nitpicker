package office;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.List;
import org.springframework.stereotype.Service;

@Service
public class SilentPathService {
    private final Payments payments;

    public SilentPathService(Payments payments) {
        this.payments = payments;
    }

    public List<Payment> onlyCaller(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> twoCallers(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> addsTheDay(LocalDateTime start, LocalDateTime end) {
        return payments.findByPaidAtBetween(start, end.plusDays(1));
    }

    public List<Payment> period(SilentPaths.Span span) {
        return payments.findByPaidAtBetween(span.from().atStartOfDay(), span.to().atStartOfDay());
    }
}
