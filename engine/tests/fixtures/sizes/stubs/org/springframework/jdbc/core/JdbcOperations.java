package org.springframework.jdbc.core;

import java.util.List;

public interface JdbcOperations {
    List<String> queryForList(String sql);
}
