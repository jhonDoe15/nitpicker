package io.vertx.sqlclient;

import io.vertx.core.Future;
import io.vertx.core.Handler;

public interface SqlConnection extends SqlClient {
    Future<Object> prepare(String sql);

    SqlConnection prepare(String sql, Handler<Object> handler);
}
