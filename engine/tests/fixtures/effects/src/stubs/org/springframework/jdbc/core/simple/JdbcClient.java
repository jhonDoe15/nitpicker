package org.springframework.jdbc.core.simple;

public interface JdbcClient {
    StatementSpec sql(String sql);

    interface StatementSpec {
        StatementSpec param(String name, Object value);

        int update();
    }
}
