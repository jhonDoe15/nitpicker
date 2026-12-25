package office;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.YearMonth;
import java.time.format.DateTimeFormatter;
import java.time.temporal.TemporalAdjusters;
import java.util.List;

/** Where the last day comes from. */
public class Ends {
    private final Payments payments;

    public Ends(Payments payments) {
        this.payments = payments;
    }

    public List<Payment> partOfARecord(Period period) {
        return payments.findByPaidAtBetween(period.from().atStartOfDay(), period.to().atStartOfDay()); // reported
    }

    public List<Payment> fieldOfARequest(Filter filter) {
        return payments.findByPaidAtBetween(
                filter.getFrom().atStartOfDay(),
                filter.getTo().atStartOfDay()); // reported
    }

    public List<Payment> readFromText(String from, String to) {
        LocalDate first = LocalDate.parse(from);
        LocalDate last = LocalDate.parse(to, DateTimeFormatter.ISO_DATE);
        return payments.findByPaidAtBetween(first.atStartOfDay(), last.atStartOfDay()); // reported
    }

    public List<Payment> todayWhenNothingWasPicked(LocalDate from, LocalDate to) {
        LocalDate last = to == null ? LocalDate.now() : to;
        return payments.findByPaidAtBetween(from.atStartOfDay(), last.atStartOfDay()); // reported
    }

    public List<Payment> noEndWhenNothingWasPicked(LocalDate from, LocalDate to) {
        LocalDateTime end = to == null ? null : to.atStartOfDay(); // reported
        return payments.findByPaidAtBetween(from.atStartOfDay(), end);
    }

    public List<Payment> oneDayIsAllowed(LocalDate from, LocalDate to) {
        if (from.isAfter(to)) {
            throw new IllegalArgumentException("The start is after the end");
        }
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Payment> onlyOneDayWasThoughtOf(LocalDate from, LocalDate to) {
        if (from.equals(to)) {
            return payments.findByPaidAtBetween(from.atStartOfDay(), from.plusDays(1).atStartOfDay());
        }
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Payment> lastDayOfAMonth(YearMonth month) {
        LocalDateTime end = month.atEndOfMonth().atStartOfDay(); // reported
        return payments.findByPaidAtBetween(month.atDay(1).atStartOfDay(), end);
    }

    public List<Payment> lastDayByAdjuster(LocalDate day) {
        LocalDate last = day.with(TemporalAdjusters.lastDayOfMonth());
        return payments.findByPaidAtBetween(day.withDayOfMonth(1).atStartOfDay(), last.atStartOfDay()); // reported
    }

    public List<Payment> lastDayByItsNumber(LocalDate day) {
        LocalDate last = day.withDayOfMonth(day.lengthOfMonth());
        return payments.findByPaidAtBetween(day.withDayOfMonth(1).atStartOfDay(), last.atStartOfDay()); // reported
    }

    public List<Payment> lastDayOfAYear(int year) {
        LocalDate last = LocalDate.of(year, 12, 31);
        return payments.findByPaidAtBetween(LocalDate.of(year, 1, 1).atStartOfDay(), last.atStartOfDay()); // reported
    }

    public List<Payment> dayBeforeTheNextMonth(LocalDate first) {
        LocalDate last = first.plusMonths(1).minusDays(1);
        return payments.findByPaidAtBetween(first.atStartOfDay(), last.atStartOfDay()); // reported
    }

    public List<Payment> lastDayOfAMonthWithAnOpenEnd(YearMonth month) {
        LocalDateTime end = month.atEndOfMonth().atStartOfDay(); // reported
        return payments.findByPaidAtGreaterThanEqualAndPaidAtLessThan(month.atDay(1).atStartOfDay(), end);
    }

    public List<Payment> theSameDayTwice(LocalDate day) {
        return payments.findByPaidAtBetween(day.atStartOfDay(), day.atStartOfDay()); // reported
    }

    public List<Payment> theSameDayTwiceWithAnOpenEnd(LocalDate day) {
        LocalDateTime end = day.atStartOfDay(); // reported
        return payments.findByPaidAtGreaterThanEqualAndPaidAtLessThan(day.atStartOfDay(), end);
    }

    public List<Payment> todayTwice() {
        LocalDate today = LocalDate.now();
        return payments.findByPaidAtBetween(today.atStartOfDay(), today.atStartOfDay()); // reported
    }
}
