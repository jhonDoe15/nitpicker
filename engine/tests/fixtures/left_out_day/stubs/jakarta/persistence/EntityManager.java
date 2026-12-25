package jakarta.persistence;

public interface EntityManager {
    <T> TypedQuery<T> createQuery(String query, Class<T> type);
}
