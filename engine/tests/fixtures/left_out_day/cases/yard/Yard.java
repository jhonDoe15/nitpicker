package yard;

import java.time.LocalDate;
import java.util.List;

/** Two conditions are one range only when both have to hold for the same row. */
public class Yard {
    private final Cleanings cleanings;

    public Yard(Cleanings cleanings) {
        this.cleanings = cleanings;
    }

    public List<Long> conditionsOnTwoRows(LocalDate day) {
        return cleanings.cleanersNotSeenSince(day.atStartOfDay());
    }

    public List<Cleaning> eitherSide(LocalDate from, LocalDate to) {
        return cleanings.outside(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Cleaning> optionalEnds(LocalDate from, LocalDate to) {
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Cleaning> aRangeNextToAnotherRow(LocalDate from, LocalDate to) {
        return cleanings.repeated(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Cleaning> aColumnThatSometimesHoldsOnlyADay(LocalDate from, LocalDate to) {
        return cleanings.findByPlannedForBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public boolean apart(Cleaning first, Cleaning second, LocalDate from, LocalDate to) {
        if (first.getDoneAt().isBefore(from.atStartOfDay())) {
            return false;
        }
        return !second.getDoneAt().isAfter(to.atStartOfDay());
    }

    public boolean within(Cleaning cleaning, LocalDate from, LocalDate to) {
        if (cleaning.getDoneAt().isBefore(from.atStartOfDay())) {
            return false;
        }
        return !cleaning.getDoneAt().isAfter(to.atStartOfDay()); // reported
    }
}
