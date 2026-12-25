package office;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.YearMonth;
import java.util.ArrayList;
import java.util.List;

/** Rows that are compared in the code, and documents. */
public class InMemory {
    private final Payments payments;
    private final Visits visits;

    public InMemory(Payments payments, Visits visits) {
        this.payments = payments;
        this.visits = visits;
    }

    public List<Visit> documents(LocalDate from, LocalDate to) {
        return visits.findByStartedAtGreaterThanEqualAndStartedAtLessThanEqual(
                from.atStartOfDay(),
                to.atStartOfDay()); // reported
    }

    public List<Visit> documentsOfAMonth(YearMonth month) {
        LocalDateTime end = month.atEndOfMonth().atStartOfDay(); // reported
        return visits.findByStartedAtBetween(month.atDay(1).atStartOfDay(), end);
    }

    public List<Visit> documentsBetweenLeaveTheEndOut(LocalDate from, LocalDate to) {
        return visits.findByStartedAtBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> filtered(List<Payment> all, LocalDate from, LocalDate to) {
        return all.stream()
                .filter(payment -> !payment.getPaidAt().isBefore(from.atStartOfDay())
                        && !payment.getPaidAt().isAfter(to.atStartOfDay())) // reported
                .toList();
    }

    public List<Payment> skipped(List<Payment> all, LocalDate from, LocalDate to) {
        LocalDateTime start = from.atStartOfDay();
        LocalDateTime end = to.atStartOfDay(); // reported
        List<Payment> found = new ArrayList<>();
        for (Payment payment : all) {
            if (payment.getPaidAt().isBefore(start) || payment.getPaidAt().isAfter(end)) {
                continue;
            }
            found.add(payment);
        }
        return found;
    }

    public List<Payment> openEnd(List<Payment> all, LocalDate from, LocalDate to) {
        return all.stream()
                .filter(payment -> !payment.getPaidAt().isBefore(from.atStartOfDay())
                        && payment.getPaidAt().isBefore(to.atStartOfDay()))
                .toList();
    }

    public List<Payment> comparedAsDays(List<Payment> all, LocalDate from, LocalDate to) {
        return all.stream()
                .filter(payment -> !payment.getPaidAt().toLocalDate().isBefore(from)
                        && !payment.getPaidAt().toLocalDate().isAfter(to))
                .toList();
    }

    public List<Payment> onlyAStart(List<Payment> all, LocalDate from) {
        return all.stream().filter(payment -> payment.getPaidAt().isAfter(from.atStartOfDay())).toList();
    }

    public boolean outsideOfBothDays(Payment payment, LocalDate from, LocalDate to) {
        return payment.getPaidAt().isAfter(to.atStartOfDay()) && payment.getMeetingAt().isAfter(from.atStartOfDay());
    }

    public boolean outside(Payment payment, LocalDate from, LocalDate to) {
        return payment.getPaidAt().isBefore(from.atStartOfDay()) || payment.getPaidAt().isAfter(to.atStartOfDay());
    }

    public boolean expired(Payment payment, LocalDate last) {
        return payment.getPaidAt().isAfter(last.atStartOfDay());
    }
}
