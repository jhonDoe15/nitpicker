package org.springframework.jdbc.core.namedparam;

import java.util.List;
import java.util.Map;

public class NamedParameterJdbcTemplate {
    public native <T> List<T> queryForList(String sql, Map<String, ?> values, Class<T> type);
}
