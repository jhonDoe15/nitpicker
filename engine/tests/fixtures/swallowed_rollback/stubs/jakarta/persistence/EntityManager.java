package jakarta.persistence;

public interface EntityManager {
    void persist(Object entity);

    void flush();

    <T> TypedQuery<T> createQuery(String text, Class<T> result);
}
