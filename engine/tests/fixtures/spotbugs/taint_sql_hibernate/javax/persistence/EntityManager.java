package javax.persistence;

public interface EntityManager {
    Query createQuery(String query);

    <T> TypedQuery<T> createQuery(String query, Class<T> type);

    Query createNativeQuery(String query);
}
