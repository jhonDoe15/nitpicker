package org.springframework.jdbc.core.namedparam;
import java.util.List;
import java.util.Map;
public interface NamedParameterJdbcOperations { <T> List<T> queryForList(String sql, Map<String, ?> paramMap, Class<T> elementType); }
