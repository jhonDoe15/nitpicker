package org.springframework.jdbc.core;

public interface JdbcOperations {
    <T> T queryForObject(String sql, RowMapper<T> mapper, Object... arguments);

    <T> T query(String sql, ResultSetExtractor<T> extractor, Object... arguments);

    int update(String sql, Object... arguments);
}
