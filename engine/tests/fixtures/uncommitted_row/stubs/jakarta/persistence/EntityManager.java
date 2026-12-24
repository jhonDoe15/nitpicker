package jakarta.persistence;

public interface EntityManager {
    void persist(Object entity);

    <T> T find(Class<T> type, Object id);

    <T> T getReference(Class<T> type, Object id);
}
