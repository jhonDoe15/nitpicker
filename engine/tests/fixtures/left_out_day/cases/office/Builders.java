package office;

import com.querydsl.core.types.dsl.BooleanExpression;
import com.querydsl.jpa.impl.JPAQueryFactory;
import java.time.LocalDate;
import java.util.List;
import org.springframework.data.jpa.domain.Specification;

/** Conditions that are built in code: criteria and QueryDSL. */
public class Builders {
    private static final QPayment PAYMENT = QPayment.payment;
    private final Payments payments;
    private final JPAQueryFactory queries;

    public Builders(Payments payments, JPAQueryFactory queries) {
        this.payments = payments;
        this.queries = queries;
    }

    public List<Payment> criteriaBetween(LocalDate from, LocalDate to) {
        return payments.findAll((root, query, builder) -> builder.between(
                root.get("paidAt"),
                from.atStartOfDay(),
                to.atStartOfDay())); // reported
    }

    public List<Payment> criteriaPair(LocalDate from, LocalDate to) {
        Specification<Payment> inside = (root, query, builder) -> builder.and(
                builder.greaterThanOrEqualTo(root.get("paidAt"), from.atStartOfDay()),
                builder.lessThanOrEqualTo(root.get("paidAt"), to.atStartOfDay())); // reported
        return payments.findAll(inside);
    }

    public List<Payment> queryDslBetween(LocalDate from, LocalDate to) {
        BooleanExpression inside = PAYMENT.paidAt.between(from.atStartOfDay(), to.atStartOfDay()); // reported
        return queries.selectFrom(PAYMENT).where(inside).fetch();
    }

    public List<Payment> queryDslPair(LocalDate from, LocalDate to) {
        BooleanExpression start = PAYMENT.paidAt.goe(from.atStartOfDay());
        return queries.selectFrom(PAYMENT).where(start.and(PAYMENT.paidAt.loe(to.atStartOfDay()))).fetch(); // reported
    }

    public List<Payment> queryDslOptionalParts(LocalDate from, LocalDate to) {
        return queries.selectFrom(PAYMENT).where(inside(from, to)).fetch();
    }

    private static BooleanExpression inside(LocalDate from, LocalDate to) {
        if (from != null && to != null) {
            return PAYMENT.paidAt.between(from.atStartOfDay(), to.atStartOfDay()); // reported
        }
        if (from != null) {
            return PAYMENT.paidAt.goe(from.atStartOfDay());
        }
        return null;
    }

    public List<Payment> criteriaWithTheNextDay(LocalDate from, LocalDate to) {
        return payments.findAll((root, query, builder) -> builder.and(
                builder.greaterThanOrEqualTo(root.get("paidAt"), from.atStartOfDay()),
                builder.lessThan(root.get("paidAt"), to.plusDays(1).atStartOfDay())));
    }

    public List<Payment> criteriaOnTwoColumns(LocalDate from, LocalDate to) {
        return payments.findAll((root, query, builder) -> builder.and(
                builder.lessThanOrEqualTo(root.get("paidAt"), to.atStartOfDay()),
                builder.greaterThanOrEqualTo(root.get("meetingAt"), from.atStartOfDay())));
    }

    public List<Payment> criteriaOnAColumnOfDays(LocalDate from, LocalDate to) {
        return payments.findAll((root, query, builder) -> builder.between(
                root.get("dueAt"),
                from.atStartOfDay(),
                to.atStartOfDay()));
    }

    public List<Payment> queryDslOnAColumnOfDays(LocalDate from, LocalDate to) {
        BooleanExpression inside = PAYMENT.dueAt.between(from.atStartOfDay(), to.atStartOfDay());
        return queries.selectFrom(PAYMENT).where(inside).fetch();
    }

    public List<Payment> queryDslWithAnOpenEnd(LocalDate from, LocalDate to) {
        BooleanExpression start = PAYMENT.paidAt.goe(from.atStartOfDay());
        return queries.selectFrom(PAYMENT).where(start.and(PAYMENT.paidAt.lt(to.atStartOfDay()))).fetch();
    }
}
