package office;

import java.time.DayOfWeek;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.YearMonth;
import java.time.temporal.TemporalAdjusters;
import java.util.List;

/** The end is already the day after, the last moment of the day, or a day that is left out on purpose. */
public class SilentEnds {
    private final Payments payments;
    private final Calendar calendar;

    public SilentEnds(Payments payments, Calendar calendar) {
        this.payments = payments;
        this.calendar = calendar;
    }

    public interface Calendar {
        LocalDate closingDay(LocalDate day);
    }

    public List<Payment> theNextDayWithAnOpenEnd(LocalDate from, LocalDate to) {
        LocalDateTime end = to.plusDays(1).atStartOfDay();
        return payments.findByPaidAtGreaterThanEqualAndPaidAtLessThan(from.atStartOfDay(), end);
    }

    public List<Payment> theNextDay(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.plusDays(1).atStartOfDay());
    }

    public List<Payment> theDayIsAddedToTheMoment(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay().plusDays(1));
    }

    public List<Payment> almostADayIsAdded(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay().plusHours(24).minusNanos(1));
    }

    public List<Payment> theLastMoment(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atTime(LocalTime.MAX));
    }

    public List<Payment> theLastMomentIsSetLater(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay().with(LocalTime.MAX));
    }

    public List<Payment> theLastSecond(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atTime(23, 59, 59));
    }

    public List<Payment> theBusinessDayEndsInTheMorning(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atTime(6, 0), to.atTime(6, 0));
    }

    public List<Payment> theDayIsMovedFirst(LocalDate from, LocalDate to) {
        to = to.plusDays(1);
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> theDayIsMovedSometimes(LocalDate from, LocalDate to, boolean whole) {
        LocalDate end = to;
        if (whole) {
            end = to.plusDays(1);
        }
        return payments.findByPaidAtBetween(from.atStartOfDay(), end.atStartOfDay());
    }

    public List<Payment> firstDayOfTheNextMonth(YearMonth month) {
        return payments.findByPaidAtBetween(
                month.atDay(1).atStartOfDay(),
                month.plusMonths(1).atDay(1).atStartOfDay());
    }

    public List<Payment> nextMonthByAdjuster(LocalDate day) {
        LocalDate next = day.with(TemporalAdjusters.firstDayOfNextMonth());
        return payments.findByPaidAtBetween(day.withDayOfMonth(1).atStartOfDay(), next.atStartOfDay());
    }

    public List<Payment> dayAfterTheLastDay(YearMonth month) {
        LocalDate end = month.atEndOfMonth().plusDays(1);
        return payments.findByPaidAtBetween(month.atDay(1).atStartOfDay(), end.atStartOfDay());
    }

    public List<Payment> aWeekLater(LocalDate monday) {
        return payments.findByPaidAtBetween(monday.atStartOfDay(), monday.plusWeeks(1).atStartOfDay());
    }

    public List<Payment> theNextMonday(LocalDate day) {
        LocalDate monday = day.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY));
        LocalDate next = day.with(TemporalAdjusters.next(DayOfWeek.MONDAY));
        return payments.findByPaidAtBetween(monday.atStartOfDay(), next.atStartOfDay());
    }

    public List<Payment> theFirstDayOfTheNextYear(int year) {
        return payments.findByPaidAtBetween(
                LocalDate.of(year, 1, 1).atStartOfDay(),
                LocalDate.of(year + 1, 1, 1).atStartOfDay());
    }

    public List<Payment> wholeDaysBeforeToday() {
        LocalDate today = LocalDate.now();
        return payments.findByPaidAtBetween(today.minusDays(7).atStartOfDay(), today.atStartOfDay());
    }

    public List<Payment> aComputedDay() {
        LocalDate today = LocalDate.now();
        return payments.findByPaidAtBetween(today.minusDays(8).atStartOfDay(), today.minusDays(1).atStartOfDay());
    }

    public List<Payment> aDayFromCodeThatIsNotShown(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), calendar.closingDay(to).atStartOfDay());
    }

    public List<Payment> theNameSaysThatTheEndIsLeftOut(LocalDate from, LocalDate toExclusive) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), toExclusive.atStartOfDay());
    }

    public List<Payment> theNameSaysNextDay(LocalDate from, LocalDate nextDay) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), nextDay.atStartOfDay());
    }

    public List<Payment> untilIsUnclear(LocalDate from, LocalDate until) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), until.atStartOfDay());
    }

    public List<Payment> aRangeOfOneDayIsRefused(LocalDate from, LocalDate to) {
        if (!from.isBefore(to)) {
            throw new IllegalArgumentException("The end has to be after the start");
        }
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> thePeriodBeforeADay(LocalDate cutoff) {
        LocalDateTime end = cutoff.atStartOfDay();
        return payments.findByPaidAtBetween(end.minusMonths(1), end);
    }

    public List<Payment> thePeriodBeforeADayFromTheDay(LocalDate cutoff) {
        return payments.findByPaidAtBetween(cutoff.minusMonths(1).atStartOfDay(), cutoff.atStartOfDay());
    }

    public List<Payment> aGetterThatAddsTheDay(Filter filter) {
        return payments.findByPaidAtBetween(filter.getFrom().atStartOfDay(), filter.getDayAfter().atStartOfDay());
    }

    public List<Payment> aSetterThatAddsTheDay(Filter filter) {
        return payments.findByPaidAtBetween(filter.getFrom().atStartOfDay(), filter.getBilledTo().atStartOfDay());
    }
}
