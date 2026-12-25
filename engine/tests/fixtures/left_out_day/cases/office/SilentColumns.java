package office;

import java.time.LocalDate;
import java.time.ZoneId;
import java.util.Date;
import java.util.List;

/** Columns that hold only days although they are set from the clock. */
public class SilentColumns {
    private static final ZoneId ZONE = ZoneId.of("Europe/Paris");
    private final Payments payments;
    private final Shifts shifts;

    public SilentColumns(Payments payments, Shifts shifts) {
        this.payments = payments;
        this.shifts = shifts;
    }

    public List<Shift> nowIsCutToTheDay(LocalDate from, LocalDate to) {
        return shifts.findByStartedOnBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Shift> anotherEntityHasAMomentOfThatName(LocalDate from, LocalDate to) {
        return shifts.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Payment> theColumnIsADate(LocalDate from, LocalDate to) {
        Date start = Date.from(from.atStartOfDay(ZONE).toInstant());
        Date end = Date.from(to.atStartOfDay(ZONE).toInstant());
        return payments.findByPrintedOnBetween(start, end);
    }
}
