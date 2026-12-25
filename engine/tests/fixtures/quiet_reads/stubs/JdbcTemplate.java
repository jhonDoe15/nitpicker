package org.springframework.jdbc.core;

public class JdbcTemplate implements JdbcOperations {
    @Override
    public <T> T queryForObject(String sql, RowMapper<T> mapper, Object... arguments) {
        return null;
    }

    @Override
    public <T> T query(String sql, ResultSetExtractor<T> extractor, Object... arguments) {
        return null;
    }

    @Override
    public int update(String sql, Object... arguments) {
        return 0;
    }
}
