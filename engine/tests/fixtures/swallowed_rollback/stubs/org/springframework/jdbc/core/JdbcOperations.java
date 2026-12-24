package org.springframework.jdbc.core;

public interface JdbcOperations {
    int update(String sql, Object... arguments);

    <T> T queryForObject(String sql, Class<T> type, Object... arguments);
}
