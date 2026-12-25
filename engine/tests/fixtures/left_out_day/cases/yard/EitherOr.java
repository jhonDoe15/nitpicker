package yard;

import com.baomidou.mybatisplus.core.conditions.query.LambdaQueryWrapper;
import com.querydsl.core.BooleanBuilder;
import com.querydsl.core.types.dsl.BooleanExpression;
import com.querydsl.core.types.dsl.Expressions;
import com.querydsl.jpa.impl.JPAQueryFactory;
import jakarta.persistence.criteria.Predicate;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.List;
import org.springframework.data.jpa.domain.Specification;

/** Conditions behind an "or" or a "not" are no range. */
public class EitherOr {
    private static final QCleaning CLEANING = QCleaning.cleaning;
    private final Cleanings cleanings;
    private final Repairs repairs;
    private final JPAQueryFactory queries;

    public EitherOr(Cleanings cleanings, Repairs repairs, JPAQueryFactory queries) {
        this.cleanings = cleanings;
        this.repairs = repairs;
        this.queries = queries;
    }

    private static Specification<Cleaning> within(LocalDate from, LocalDate to) {
        return (root, query, builder) -> builder.between(
                root.get("doneAt"), from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    private static Specification<Cleaning> inside(LocalDate from, LocalDate to) {
        return (root, query, builder) -> builder.between(root.get("doneAt"), from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Cleaning> aSpecification(LocalDate from, LocalDate to) {
        return cleanings.findAll(within(from, to));
    }

    public List<Cleaning> aSpecificationTurnedRound(LocalDate from, LocalDate to) {
        return cleanings.findAll(Specification.not(inside(from, to)));
    }

    public List<Cleaning> collectedAndJoined(LocalDate from, LocalDate to, Long cleaner) {
        return cleanings.findAll((root, query, builder) -> {
            List<Predicate> all = new ArrayList<>();
            var few = builder.between(root.get("cleanerId"), 1L, 9L);
            all.add(builder.or(few, builder.not(builder.between(root.get("cleanerId"), 3L, 4L))));
            if (from != null) {
                all.add(builder.greaterThanOrEqualTo(root.get("doneAt"), from.atStartOfDay()));
            }
            if (to != null) {
                all.add(builder.lessThanOrEqualTo(root.get("doneAt"), to.atStartOfDay())); // reported
            }
            return builder.and(all.toArray(new Predicate[0]));
        });
    }

    public List<Cleaning> collectedAndEither(LocalDate from, LocalDate to) {
        return cleanings.findAll((root, query, builder) -> {
            List<Predicate> any = new ArrayList<>();
            any.add(builder.greaterThanOrEqualTo(root.get("doneAt"), from.atStartOfDay()));
            any.add(builder.lessThanOrEqualTo(root.get("doneAt"), to.atStartOfDay()));
            return builder.or(any.toArray(new Predicate[0]));
        });
    }

    public List<Cleaning> collectedThroughAStream(LocalDate from, LocalDate to) {
        return cleanings.findAll((root, query, builder) -> {
            List<Predicate> any = new ArrayList<>();
            any.add(builder.greaterThanOrEqualTo(root.get("doneAt"), from.atStartOfDay()));
            any.add(builder.lessThanOrEqualTo(root.get("doneAt"), to.atStartOfDay()));
            return builder.or(any.stream().toArray(Predicate[]::new));
        });
    }

    public List<Cleaning> oneOfThree(LocalDate from, LocalDate to) {
        return cleanings.findAll((root, query, builder) -> builder.or(
                builder.greaterThanOrEqualTo(root.get("doneAt"), from.atStartOfDay()),
                builder.between(root.get("cleanerId"), 1L, 9L),
                builder.lessThanOrEqualTo(root.get("doneAt"), to.atStartOfDay())));
    }

    public List<Cleaning> aRangeAsOneOfTwo(LocalDate from, LocalDate to) {
        return cleanings.findAll((root, query, builder) -> builder.or(
                builder.between(root.get("cleanerId"), 1L, 9L),
                builder.between(root.get("doneAt"), from.atStartOfDay(), to.atStartOfDay()))); // reported
    }

    public List<Cleaning> notInside(LocalDate from, LocalDate to) {
        return cleanings.findAll((root, query, builder) ->
                builder.not(builder.between(root.get("doneAt"), from.atStartOfDay(), to.atStartOfDay())));
    }

    public List<Cleaning> insideThenNot(LocalDate from, LocalDate to) {
        return cleanings.findAll((root, query, builder) ->
                builder.between(root.get("doneAt"), from.atStartOfDay(), to.atStartOfDay()).not());
    }

    private static BooleanExpression during(LocalDate from, LocalDate to) {
        return CLEANING.doneAt.between(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Cleaning> aHelperTurnedRound(LocalDate from, LocalDate to) {
        return queries.selectFrom(CLEANING).where(during(from, to).not()).fetch();
    }

    public List<Cleaning> builtWithOr(LocalDate from, LocalDate to) {
        BooleanBuilder any = new BooleanBuilder();
        any.or(CLEANING.doneAt.goe(from.atStartOfDay()));
        any.or(CLEANING.doneAt.loe(to.atStartOfDay()));
        return queries.selectFrom(CLEANING).where(any).fetch();
    }

    public List<Cleaning> builtWithAnd(LocalDate from, LocalDate to) {
        BooleanBuilder all = new BooleanBuilder();
        all.and(CLEANING.doneAt.goe(from.atStartOfDay()));
        all.and(CLEANING.doneAt.loe(to.atStartOfDay())); // reported
        return queries.selectFrom(CLEANING).where(all).fetch();
    }

    public List<Cleaning> anyOfTwo(LocalDate from, LocalDate to) {
        var since = CLEANING.doneAt.goe(from.atStartOfDay());
        return queries.selectFrom(CLEANING)
                .where(Expressions.anyOf(since, CLEANING.doneAt.loe(to.atStartOfDay())))
                .fetch();
    }

    public List<Cleaning> allOfTwo(LocalDate from, LocalDate to) {
        var since = CLEANING.doneAt.goe(from.atStartOfDay());
        return queries.selectFrom(CLEANING)
                .where(Expressions.allOf(since, CLEANING.doneAt.loe(to.atStartOfDay()))) // reported
                .fetch();
    }

    public List<Repair> aWrapperTurnedRound(LocalDate from, LocalDate to) {
        return repairs.selectList(new LambdaQueryWrapper<Repair>()
                .not(one -> one.between(Repair::getMadeAt, from.atStartOfDay(), to.atStartOfDay())));
    }

    public List<Cleaning> theLastDayAndLater(LocalDate from, LocalDate to) {
        return cleanings.openEnded(from.atStartOfDay(), to.atStartOfDay());
    }
}
