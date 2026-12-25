package office;

import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.YearMonth;
import java.time.ZoneOffset;
import java.time.temporal.ChronoUnit;
import java.util.List;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestParam;

/** The rest of the day is added after the conversion, or something else says that the end is right. */
public class SilentMoments {
    private final Payments payments;

    public SilentMoments(Payments payments) {
        this.payments = payments;
    }

    public List<Payment> aDayIsAddedToTheInstant(LocalDate from, LocalDate to) {
        Instant end = to.atStartOfDay(ZoneOffset.UTC).toInstant().plus(1, ChronoUnit.DAYS);
        return payments.findByBookedAtBetween(from.atStartOfDay(ZoneOffset.UTC).toInstant(), end);
    }

    public List<Payment> aDurationIsAdded(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay().plus(Duration.ofDays(1)));
    }

    public List<Payment> secondsAreAdded(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay().plusSeconds(86_399));
    }

    public List<Payment> theHourIsSet(LocalDate from, LocalDate to) {
        LocalDateTime end = to.atStartOfDay().withHour(23).withMinute(59).withSecond(59);
        return payments.findByPaidAtBetween(from.atStartOfDay(), end);
    }

    public List<Payment> tomorrowWhenNothingWasPicked(LocalDate from, LocalDate to) {
        LocalDate end = to == null ? LocalDate.now().plusDays(1) : to;
        return payments.findByPaidAtBetween(from.atStartOfDay(), end.atStartOfDay());
    }

    public List<Payment> periodsThatFollowEachOther(YearMonth month) {
        LocalDate start = month.minusMonths(1).atEndOfMonth();
        LocalDate end = month.atEndOfMonth();
        return payments.findByPaidAtGreaterThanEqualAndPaidAtLessThan(start.atStartOfDay(), end.atStartOfDay());
    }

    public List<Payment> everythingOutsideOfTheRange(LocalDate from, LocalDate to) {
        return payments.findByPaidAtNotBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> theQueryNamesAnOpenEnd(LocalDate from, LocalDate to) {
        return payments.namedOpenEnd(from.atStartOfDay(), to.atStartOfDay());
    }

    @GetMapping("/moments")
    public List<Payment> theRequestNamesAnOpenEnd(
            @RequestParam LocalDate from,
            @RequestParam("toExclusive") LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay());
    }
}
