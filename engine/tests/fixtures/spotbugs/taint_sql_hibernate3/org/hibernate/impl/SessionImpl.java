package org.hibernate.impl;

import org.hibernate.Query;
import org.hibernate.SQLQuery;

public class SessionImpl implements org.hibernate.classic.Session {
    public Query createQuery(String query) {
        return null;
    }

    public SQLQuery createSQLQuery(String query) {
        return null;
    }

    public Query getNamedQuery(String name) {
        return null;
    }
}
