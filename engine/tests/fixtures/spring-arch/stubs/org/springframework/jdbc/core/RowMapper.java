package org.springframework.jdbc.core;

import java.sql.ResultSet;

public interface RowMapper<T> {
  T mapRow(ResultSet rows, int number);
}
