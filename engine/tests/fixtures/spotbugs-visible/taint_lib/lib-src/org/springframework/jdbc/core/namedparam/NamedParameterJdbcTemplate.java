package org.springframework.jdbc.core.namedparam;
import java.util.List;
import java.util.Map;
public class NamedParameterJdbcTemplate implements NamedParameterJdbcOperations { public <T> List<T> queryForList(String sql, Map<String, ?> paramMap, Class<T> elementType) { return List.of(); } }
