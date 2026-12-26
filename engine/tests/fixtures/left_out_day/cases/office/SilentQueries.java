package office;

import java.time.Duration;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.temporal.ChronoUnit;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

/** The query leaves the end out on purpose, reads whole days, adds the day itself, or is no range. */
public class SilentQueries {
    private final Payments payments;

    public SilentQueries(Payments payments) {
        this.payments = payments;
    }

    public List<Payment> openEnd(LocalDate from, LocalDate to) {
        return payments.findByPaidAtGreaterThanEqualAndPaidAtLessThan(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> afterAndBefore(LocalDate from, LocalDate to) {
        return payments.findByPaidAtAfterAndPaidAtBefore(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> writtenOpenEnd(LocalDate from, LocalDate to) {
        return payments.before(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> theColumnIsCutToTheDay(LocalDate from, LocalDate to) {
        return payments.onDays(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> theNativeColumnIsCutToTheDay(LocalDate from, LocalDate to) {
        return payments.onNativeDays(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> theQueryAddsTheDay(LocalDate from, LocalDate to) {
        return payments.withTheNextDay(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> theColumnHoldsOnlyDays(LocalDate from, LocalDate to) {
        return payments.findByDueAtBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> theColumnSometimesHoldsOnlyADay(LocalDate from, LocalDate to) {
        return payments.findByClosedAtBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> nothingShowsWhatTheColumnHolds(LocalDate from, LocalDate to) {
        return payments.findByMeetingAtBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> aColumnOfDays(LocalDate from, LocalDate to) {
        return payments.findByValueDayBetween(from, to);
    }

    public void everythingUpToADay(LocalDate day) {
        payments.deleteByPaidAtLessThanEqual(day.atStartOfDay());
    }

    public List<Payment> theStateOnADay(LocalDate day) {
        return payments.findByPaidAtLessThanEqual(day.atStartOfDay());
    }

    public List<Payment> twoColumnsThatOverlapAPeriod(LocalDate from, LocalDate to) {
        return payments.findByPaidAtLessThanEqualAndMeetingAtGreaterThanEqual(to.atStartOfDay(), from.atStartOfDay());
    }

    public List<Payment> theLastDayIsReadOnItsOwn(LocalDate from, LocalDate to) {
        LocalDateTime last = to.atStartOfDay();
        List<Payment> found = new ArrayList<>(payments.findByPaidAtBetween(from.atStartOfDay(), last));
        found.addAll(payments.findByPaidAtBetween(last, to.plusDays(1).atStartOfDay()));
        return found;
    }

    public List<Payment> dayByDay(LocalDate from, LocalDate to) {
        List<Payment> found = new ArrayList<>();
        for (LocalDate day = from; !day.isAfter(to); day = day.plusDays(1)) {
            found.addAll(payments.findByPaidAtBetween(day.atStartOfDay(), day.plusDays(1).atStartOfDay()));
        }
        return found;
    }

    public long wholeDays(LocalDate from, LocalDate to) {
        return Duration.between(from.atStartOfDay(), to.atStartOfDay()).toDays();
    }

    public long wholeHours(LocalDate from, LocalDate to) {
        return ChronoUnit.HOURS.between(from.atStartOfDay(), to.atStartOfDay());
    }

    public void handedToCodeThatIsNotShown(LocalDate to, Consumer<LocalDateTime> next) {
        next.accept(to.atStartOfDay());
    }
}
