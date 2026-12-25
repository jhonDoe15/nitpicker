package jakarta.persistence;

public interface TypedQuery<T> {
    TypedQuery<T> setParameter(String name, Object value);

    T getSingleResult();
}
