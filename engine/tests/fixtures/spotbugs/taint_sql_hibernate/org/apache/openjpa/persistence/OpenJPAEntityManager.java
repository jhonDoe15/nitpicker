package org.apache.openjpa.persistence;

public interface OpenJPAEntityManager extends javax.persistence.EntityManager {
    OpenJPAQuery createQuery(String query);

    OpenJPAQuery createNativeQuery(String query);
}
