package p;

import io.vertx.core.Handler;
import io.vertx.sqlclient.Pool;
import io.vertx.sqlclient.SqlClient;
import io.vertx.sqlclient.SqlConnection;
import java.util.Collection;
import java.util.Vector;
import javax.jdo.Extent;
import javax.jdo.PersistenceManager;
import javax.jdo.Query;
import javax.servlet.http.HttpServletRequest;
import org.apache.turbine.om.peer.BasePeer;
import org.apache.turbine.util.db.pool.DBConnection;
import q.UserPeer;

public class L {
    Object jdo(PersistenceManager manager, Extent extent, Collection all, HttpServletRequest request, String filter) {
        manager.newQuery(request.getParameter("q"));
        manager.newQuery("javax.jdo.query.SQL", request.getParameter("q"));
        manager.newQuery(request.getParameter("l"), "select 1");
        manager.newQuery(String.class, filter);
        manager.newQuery(extent, "x > 1");
        manager.newQuery(String.class, all, request.getParameter("f"));
        manager.newNamedQuery(String.class, request.getParameter("n"));
        return manager.newQuery(String.class);
    }

    void jdoQuery(Query query, HttpServletRequest request, String grouping) {
        query.setFilter(request.getParameter("f"));
        query.setGrouping(grouping);
        query.setOrdering(request.getParameter("o"));
    }

    Vector turbine(HttpServletRequest request, String query, DBConnection connection) {
        BasePeer.executeQuery(request.getParameter("q"));
        BasePeer.executeQuery(query, "db");
        BasePeer.executeQuery("select 1", request.getParameter("d"), true);
        BasePeer.executeQuery(query, 0, 10, "db", false);
        BasePeer.executeQuery(query, true, connection);
        BasePeer.executeQuery(request.getParameter("q"), 0, 10, false, connection);
        BasePeer.executeStatement(request.getParameter("q"));
        return UserPeer.executeQuery(request.getParameter("q"));
    }

    Object vertx(SqlClient client, SqlConnection connection, Pool pool, HttpServletRequest request, String sql) {
        client.query(request.getParameter("q"));
        client.preparedQuery(sql);
        pool.query("select 1");
        pool.preparedQuery(request.getParameter("q"));
        connection.query(sql);
        connection.prepare(request.getParameter("q"), (Handler<Object>) null);
        return connection.prepare(sql);
    }
}
