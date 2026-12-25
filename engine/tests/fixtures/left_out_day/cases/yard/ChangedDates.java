package yard;

import java.sql.Timestamp;
import java.time.LocalDate;
import java.time.Period;
import java.time.ZoneId;
import java.time.temporal.ChronoUnit;
import java.util.Date;
import java.util.List;

/** A date that is moved in place, and a range of one day that is refused in other words. */
public class ChangedDates {
    private static final long DAY = 86_400_000L;
    private final Washing.Washings washings;
    private final Cleanings cleanings;

    public ChangedDates(Washing.Washings washings, Cleanings cleanings) {
        this.washings = washings;
        this.cleanings = cleanings;
    }

    private static Date dateOf(LocalDate day) {
        return Date.from(day.atStartOfDay(ZoneId.of("UTC")).toInstant());
    }

    private static void toTheEnd(Timestamp moment) {
        moment.setTime(moment.getTime() + DAY - 1);
    }

    private List<Washing> untilTheEnd(Date from, Date to) {
        to.setHours(23);
        return washings.findByStartedAtBetween(from, to);
    }

    public List<Washing> leftAsItIs(LocalDate from, LocalDate to) {
        Date start = Timestamp.valueOf(from.atStartOfDay());
        Date end = Timestamp.valueOf(to.atStartOfDay()); // reported
        System.out.println(end.getTime());
        return washings.findByStartedAtBetween(start, end);
    }

    public List<Washing> setTime(LocalDate from, LocalDate to) {
        Date end = new Date(Timestamp.valueOf(to.atStartOfDay()).getTime());
        end.setTime(end.getTime() + DAY);
        return washings.findByStartedAtBetween(Timestamp.valueOf(from.atStartOfDay()), end);
    }

    public List<Washing> setHours(LocalDate from, LocalDate to) {
        Date end = dateOf(to);
        end.setHours(23);
        return washings.findByStartedAtBetween(dateOf(from), end);
    }

    public List<Washing> setInAHelper(LocalDate from, LocalDate to) {
        Timestamp end = Timestamp.valueOf(to.atStartOfDay());
        toTheEnd(end);
        return washings.findByStartedAtBetween(Timestamp.valueOf(from.atStartOfDay()), end);
    }

    public List<Washing> setByTheOneThatAsks(LocalDate from, LocalDate to) {
        return untilTheEnd(Timestamp.valueOf(from.atStartOfDay()), Timestamp.valueOf(to.atStartOfDay()));
    }

    public List<Cleaning> atLeastADayBetween(LocalDate from, LocalDate to) {
        if (ChronoUnit.DAYS.between(from, to) < 1) {
            throw new IllegalArgumentException("at least one night");
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Cleaning> theNextDayIsNotTooLate(LocalDate from, LocalDate to) {
        if (from.plusDays(1).isAfter(to)) {
            throw new IllegalArgumentException("at least one night");
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Cleaning> noDaysUntil(LocalDate from, LocalDate to) {
        if (from.until(to).getDays() == 0 || Period.between(from, to).isNegative()) {
            return List.of();
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Cleaning> atMostAMonth(LocalDate from, LocalDate to) {
        if (ChronoUnit.DAYS.between(from, to) > 31 || to.isBefore(from.minusDays(1))) {
            throw new IllegalArgumentException("at most a month");
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay()); // reported
    }
}
