package org.springframework.jdbc.core.namedparam;

import java.util.List;

public interface NamedParameterJdbcOperations {
    List<String> queryForList(String sql);
}
