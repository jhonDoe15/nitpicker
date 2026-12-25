package jakarta.persistence.criteria;

public interface Path<T> extends Expression<T> {
    <Y> Path<Y> get(String name);
}
