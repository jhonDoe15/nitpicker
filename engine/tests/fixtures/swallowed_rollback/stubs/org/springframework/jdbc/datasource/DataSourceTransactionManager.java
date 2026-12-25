package org.springframework.jdbc.datasource;

import javax.sql.DataSource;
import org.springframework.transaction.PlatformTransactionManager;

public class DataSourceTransactionManager implements PlatformTransactionManager {
    public DataSourceTransactionManager(DataSource source) {}

    public void setGlobalRollbackOnParticipationFailure(boolean marks) {}
}
