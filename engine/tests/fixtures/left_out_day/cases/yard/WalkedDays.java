package yard;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.List;

/** The method shows whether the last day is part of its range. */
public class WalkedDays {
    private final Cleanings cleanings;

    public WalkedDays(Cleanings cleanings) {
        this.cleanings = cleanings;
    }

    public List<LocalDate> untilTheLast(LocalDate from, LocalDate to) {
        List<LocalDate> free = new ArrayList<>();
        var done = cleanings.search(from.atStartOfDay(), to.atStartOfDay());
        LocalDate day = from;
        while (day.isBefore(to)) {
            LocalDate one = day;
            if (done.stream().noneMatch(each -> each.getDoneAt().toLocalDate().equals(one))) {
                free.add(day);
            }
            day = day.plusDays(1);
        }
        return free;
    }

    public int whileTheLastIsLater(LocalDate from, LocalDate to) {
        int days = 0;
        for (LocalDate day = from; to.isAfter(day); day = day.plusDays(1)) {
            days++;
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay()).size() / days;
    }

    public long listedDays(LocalDate from, LocalDate to) {
        return from.datesUntil(to).count() - cleanings.search(from.atStartOfDay(), to.atStartOfDay()).size();
    }

    public String theDayBeforeIsTheLast(LocalDate from, LocalDate to) {
        LocalDate lastDay = to.minusDays(1);
        return lastDay + ": " + cleanings.search(from.atStartOfDay(), to.atStartOfDay()).size();
    }

    public int withTheLast(LocalDate from, LocalDate to) {
        int days = 0;
        for (LocalDate day = from; !day.isAfter(to); day = day.plusDays(1)) {
            days += day.isBefore(to) ? 1 : 2;
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay()).size() / days; // reported
    }

    public int beforeOrOnTheLast(LocalDate from, LocalDate to) {
        int days = 0;
        for (LocalDate day = from; day.isBefore(to) || day.isEqual(to); day = day.plusDays(1)) {
            days++;
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay()).size() / days; // reported
    }

    public int beforeOrTheSameAsTheLast(LocalDate from, LocalDate to) {
        int days = 0;
        for (LocalDate day = from; day.isBefore(to) || day.equals(to); day = day.plusDays(1)) {
            days++;
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay()).size() / days; // reported
    }

    public int theLastIsLaterOrTheSame(LocalDate from, LocalDate to) {
        int days = 0;
        for (LocalDate day = from; to.isAfter(day) || to.isEqual(day); day = day.plusDays(1)) {
            days++;
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay()).size() / days; // reported
    }

    public boolean theDayBeforeIsShown(LocalDate from, LocalDate to, LocalDate shown) {
        boolean near = shown.equals(to.minusDays(1));
        return near && cleanings.search(from.atStartOfDay(), to.atStartOfDay()).isEmpty(); // reported
    }

    public int upToTheDayBefore(LocalDate from, LocalDate to) {
        int days = 0;
        for (LocalDate day = from; !day.isAfter(to.minusDays(1)); day = day.plusDays(1)) {
            days++;
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay()).size() / days;
    }

    public List<Cleaning> inOrder(LocalDate from, LocalDate to) {
        if (to.isBefore(from)) {
            throw new IllegalArgumentException("the wrong way round");
        }
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public int aCheckInAnotherLoop(LocalDate from, LocalDate to, List<LocalDate> holidays) {
        int found = 0;
        for (LocalDate holiday : holidays) {
            found += holiday.isBefore(to) ? 1 : 0;
        }
        return found + cleanings.search(from.atStartOfDay(), to.atStartOfDay()).size(); // reported
    }
}
