package jakarta.persistence;

public interface EntityManager {
    void clear();

    void refresh(Object entity);

    void remove(Object entity);

    boolean contains(Object entity);
}
