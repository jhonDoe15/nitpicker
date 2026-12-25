package office;

import java.sql.Timestamp;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.Date;
import java.util.List;

/** Every way to write the first moment of a day. */
public class Conversions {
    private static final ZoneId ZONE = ZoneId.of("Europe/Paris");
    private final Payments payments;

    public Conversions(Payments payments) {
        this.payments = payments;
    }

    public List<Payment> inAVariable(LocalDate from, LocalDate to) {
        LocalDateTime start = from.atStartOfDay();
        LocalDateTime end = to.atStartOfDay(); // reported
        return payments.findByPaidAtBetween(start, end);
    }

    public List<Payment> inAZone(LocalDate from, LocalDate to) {
        var start = from.atStartOfDay(ZONE).toInstant();
        var end = to.atStartOfDay(ZONE).toInstant(); // reported
        return payments.findByBookedAtBetween(start, end);
    }

    public List<Payment> withAnOffset(LocalDate from, LocalDate to) {
        var start = from.atStartOfDay().toInstant(ZoneOffset.UTC);
        var end = to.atStartOfDay().toInstant(ZoneOffset.UTC); // reported
        return payments.findByBookedAtBetween(start, end);
    }

    public List<Payment> zoneAddedLater(LocalDate from, LocalDate to) {
        var start = from.atStartOfDay().atZone(ZONE).toInstant();
        var end = to.atStartOfDay().atZone(ZONE).toInstant(); // reported
        return payments.findByBookedAtBetween(start, end);
    }

    public List<Payment> asATimestamp(LocalDate from, LocalDate to) {
        Timestamp start = Timestamp.valueOf(from.atStartOfDay());
        Timestamp end = Timestamp.valueOf(to.atStartOfDay()); // reported
        return payments.findByRefundedAtBetween(start, end);
    }

    public List<Payment> smallestTime(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atTime(LocalTime.MIN), to.atTime(LocalTime.MIN)); // reported
    }

    public List<Payment> midnight(LocalDate from, LocalDate to) {
        LocalDateTime end = LocalDateTime.of(to, LocalTime.MIDNIGHT); // reported
        return payments.findByPaidAtBetween(LocalDateTime.of(from, LocalTime.MIDNIGHT), end);
    }

    public List<Payment> atMidnight(LocalDate from, LocalDate to) {
        LocalDateTime end = to.atTime(LocalTime.MIDNIGHT); // reported
        return payments.findByPaidAtBetween(from.atTime(LocalTime.MIDNIGHT), end);
    }

    public List<Payment> asADate(LocalDate from, LocalDate to) {
        Date start = Date.from(from.atStartOfDay(ZONE).toInstant());
        Date end = Date.from(to.atStartOfDay(ZONE).toInstant()); // reported
        return payments.findByPrintedAtBetween(start, end);
    }

    public List<Payment> zeroHours(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atTime(0, 0), to.atTime(0, 0)); // reported
    }

    public List<Payment> oneConversionForTwoQueries(LocalDate from, LocalDate to) {
        LocalDateTime start = from.atStartOfDay();
        LocalDateTime end = to.atStartOfDay(); // reported
        List<Payment> found = payments.findByPaidAtBetween(start, end);
        return found.isEmpty() ? payments.upTo(start, end) : found;
    }
}
