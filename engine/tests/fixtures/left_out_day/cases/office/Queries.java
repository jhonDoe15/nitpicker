package office;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.List;

/** The end is a day that the caller picked, and the query compares it with a moment. */
public class Queries {
    private final Payments payments;

    public Queries(Payments payments) {
        this.payments = payments;
    }

    public List<Payment> derivedBetween(LocalDate from, LocalDate to) {
        return payments.findByPaidAtBetween(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public long betweenAfterAnotherCondition(Long id, LocalDate from, LocalDate to) {
        return payments.countByIdAndPaidAtBetween(id, from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Payment> derivedPair(LocalDate from, LocalDate to) {
        return payments.findByPaidAtGreaterThanEqualAndPaidAtLessThanEqual(
                from.atStartOfDay(),
                to.atStartOfDay()); // reported
    }

    public List<Payment> writtenBetweenWithOtherParameterNames(LocalDate from, LocalDate to) {
        return payments.between(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Payment> writtenPair(LocalDate from, LocalDate to) {
        return payments.upTo(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public long writtenTheOtherWayRound(LocalDate from, LocalDate to) {
        return payments.countInside(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Payment> nativeSql(LocalDate from, LocalDate to) {
        return payments.nativeBetween(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Payment> theStartOfTheRangeIsAMoment(LocalDate to) {
        LocalDateTime first = payments.findById(1L).orElseThrow().getPaidAt();
        return payments.findByPaidAtBetween(first, to.atStartOfDay()); // reported
    }
}
