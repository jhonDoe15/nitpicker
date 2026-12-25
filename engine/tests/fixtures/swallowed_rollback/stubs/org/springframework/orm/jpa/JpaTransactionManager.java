package org.springframework.orm.jpa;

import jakarta.persistence.EntityManagerFactory;
import org.springframework.transaction.PlatformTransactionManager;

public class JpaTransactionManager implements PlatformTransactionManager {
    public JpaTransactionManager(EntityManagerFactory factory) {}

    public void setGlobalRollbackOnParticipationFailure(boolean marks) {}
}
