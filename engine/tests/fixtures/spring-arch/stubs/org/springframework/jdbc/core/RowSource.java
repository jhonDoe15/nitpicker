package org.springframework.jdbc.core;

import java.sql.ResultSet;

public abstract class RowSource {
  protected abstract ResultSet rows();
}
