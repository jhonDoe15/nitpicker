package jakarta.persistence;

public interface EntityManager {
    <T> T find(Class<T> type, Object id);

    <T> T find(Class<T> type, Object id, LockModeType mode);

    <T> T merge(T entity);

    void lock(Object entity, LockModeType mode);

    void refresh(Object entity);

    void refresh(Object entity, LockModeType mode);

    void detach(Object entity);

    void flush();
}
