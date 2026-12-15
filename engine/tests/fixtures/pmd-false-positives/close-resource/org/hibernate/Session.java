package org.hibernate;

public interface Session extends AutoCloseable {
  SessionFactory getSessionFactory();
}
