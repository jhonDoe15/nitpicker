package org.springframework.jdbc.core;

public class JdbcTemplate implements JdbcOperations {
    @Override
    public int update(String sql, Object... arguments) {
        return 0;
    }

    @Override
    public <T> T queryForObject(String sql, Class<T> type, Object... arguments) {
        return null;
    }
}
