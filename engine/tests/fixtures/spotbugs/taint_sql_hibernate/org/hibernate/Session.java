package org.hibernate;

import org.hibernate.query.NativeQuery;
import org.hibernate.query.Query;

public interface Session extends javax.persistence.EntityManager {
    Query createQuery(String query);

    <T> Query<T> createQuery(String query, Class<T> type);

    NativeQuery createSQLQuery(String query);

    NativeQuery createNativeQuery(String query);
}
