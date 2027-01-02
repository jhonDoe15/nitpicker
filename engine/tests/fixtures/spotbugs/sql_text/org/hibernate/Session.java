package org.hibernate; public interface Session { Object createQuery(String s); Object createSQLQuery(String s); }
