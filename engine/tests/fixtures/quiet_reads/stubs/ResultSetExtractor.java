package org.springframework.jdbc.core;

public interface ResultSetExtractor<T> {
    T extractData(java.sql.ResultSet rows) throws java.sql.SQLException;
}
