package io.vertx.sqlclient;

public interface SqlClient {
    Query<Object> query(String sql);

    PreparedQuery<Object> preparedQuery(String sql);

    void close();
}
