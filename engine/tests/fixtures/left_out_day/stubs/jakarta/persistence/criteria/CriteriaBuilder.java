package jakarta.persistence.criteria;

public interface CriteriaBuilder {
    <Y extends Comparable<? super Y>> Predicate between(Expression<? extends Y> value, Y low, Y high);

    <Y extends Comparable<? super Y>> Predicate greaterThanOrEqualTo(Expression<? extends Y> value, Y low);

    <Y extends Comparable<? super Y>> Predicate lessThanOrEqualTo(Expression<? extends Y> value, Y high);

    <Y extends Comparable<? super Y>> Predicate lessThan(Expression<? extends Y> value, Y high);

    Predicate and(Predicate... parts);

    Predicate or(Predicate first, Predicate second);
}
