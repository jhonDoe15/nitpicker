package yard;

import java.time.LocalDate;
import java.util.List;

/** A start with more ways to be made than the engine keeps apart. */
public class Periods {
    private final Cleanings cleanings;

    public Periods(Cleanings cleanings) {
        this.cleanings = cleanings;
    }

    public enum Period { WEEK, FORTNIGHT, MONTH, QUARTER, HALF_YEAR, YEAR, TWO_YEARS, FIVE_YEARS, TEN_YEARS }

    public List<Cleaning> back(Period period, LocalDate to) {
        LocalDate from = switch (period) {
            case WEEK -> to.minusWeeks(1);
            case FORTNIGHT -> to.minusWeeks(2);
            case MONTH -> to.minusMonths(1);
            case QUARTER -> to.minusMonths(3);
            case HALF_YEAR -> to.minusMonths(6);
            case YEAR -> to.minusYears(1);
            case TWO_YEARS -> to.minusYears(2);
            case FIVE_YEARS -> to.minusYears(5);
            case TEN_YEARS -> to.minusYears(10);
        };
        return cleanings.search(from.atStartOfDay(), to.atStartOfDay());
    }
}
