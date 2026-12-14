package org.hibernate;

public interface Session {
    Query createQuery(String query);

    SQLQuery createSQLQuery(String query);

    Query getNamedQuery(String name);
}
