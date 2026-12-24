package org.springframework.jdbc.core;

import java.util.List;

public class JdbcTemplate {
    public native <T> List<T> queryForList(String sql, Class<T> type, Object... values);
}
