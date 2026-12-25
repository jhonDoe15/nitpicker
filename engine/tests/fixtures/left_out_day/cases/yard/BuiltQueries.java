package yard;

import com.baomidou.mybatisplus.core.conditions.query.LambdaQueryWrapper;
import com.querydsl.jpa.impl.JPAQueryFactory;
import jakarta.persistence.EntityManager;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.List;

/** Conditions of two queries, or of either side of an "or", are no range. */
public class BuiltQueries {
    private static final QCleaning CLEANING = QCleaning.cleaning;
    private static final String SINCE = "select c from Cleaning c where c.doneAt >= :day";
    private static final String BEFORE = "select c from Cleaning c where c.doneAt < :day";
    private final Cleanings cleanings;
    private final Repairs repairs;
    private final JPAQueryFactory queries;
    private final EntityManager manager;

    public BuiltQueries(Cleanings cleanings, Repairs repairs, JPAQueryFactory queries, EntityManager manager) {
        this.cleanings = cleanings;
        this.repairs = repairs;
        this.queries = queries;
        this.manager = manager;
    }

    public List<Repair> ofTodayElseOlder() {
        LocalDateTime start = LocalDate.now().atStartOfDay();
        List<Repair> today = repairs.selectList(new LambdaQueryWrapper<Repair>().ge(Repair::getMadeAt, start));
        if (!today.isEmpty()) {
            return today;
        }
        return repairs.selectList(new LambdaQueryWrapper<Repair>().lt(Repair::getMadeAt, start));
    }

    public List<Repair> eitherSideOfAWrapper(LocalDate from, LocalDate to) {
        var outside = new LambdaQueryWrapper<Repair>();
        outside.ge(Repair::getMadeAt, from.atStartOfDay()).or().le(Repair::getMadeAt, to.atStartOfDay());
        return repairs.selectList(outside);
    }

    public List<Cleaning> parametersOfTwoQueries(LocalDate day) {
        List<Cleaning> since = manager.createQuery(SINCE, Cleaning.class)
                .setParameter("day", day.atStartOfDay())
                .getResultList();
        return since.isEmpty()
                ? manager.createQuery(BEFORE, Cleaning.class).setParameter("day", day.atStartOfDay()).getResultList()
                : since;
    }

    public List<Cleaning> eitherSideOfACriteria(LocalDate from, LocalDate to) {
        return cleanings.findAll((root, query, builder) -> builder.or(
                builder.greaterThanOrEqualTo(root.get("doneAt"), from.atStartOfDay()),
                builder.lessThanOrEqualTo(root.get("doneAt"), to.atStartOfDay())));
    }

    public List<Cleaning> eitherSideOfQueryDsl(LocalDate from, LocalDate to) {
        var since = CLEANING.doneAt.goe(from.atStartOfDay());
        return queries.selectFrom(CLEANING).where(since.or(CLEANING.doneAt.loe(to.atStartOfDay()))).fetch();
    }

    public int twoQueryDslQueries(LocalDate from, LocalDate to) {
        int since = queries.selectFrom(CLEANING).where(CLEANING.doneAt.goe(from.atStartOfDay())).fetch().size();
        return since + queries.selectFrom(CLEANING).where(CLEANING.doneAt.loe(to.atStartOfDay())).fetch().size();
    }

    public List<Repair> oneWrapperInSteps(LocalDate from, LocalDate to) {
        var inside = new LambdaQueryWrapper<Repair>();
        inside.ge(Repair::getMadeAt, from.atStartOfDay());
        if (to != null) {
            inside.le(Repair::getMadeAt, to.atStartOfDay()); // reported
        }
        return repairs.selectList(inside);
    }
}
