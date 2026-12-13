package org.apache.turbine.om.peer;

import java.util.Vector;
import org.apache.turbine.util.db.pool.DBConnection;

public abstract class BasePeer {
    public static Vector executeQuery(String query) {
        return null;
    }

    public static Vector executeQuery(String query, String database) {
        return null;
    }

    public static Vector executeQuery(String query, String database, boolean single) {
        return null;
    }

    public static Vector executeQuery(String query, int start, int count, String database, boolean single) {
        return null;
    }

    public static Vector executeQuery(String query, boolean single, DBConnection connection) {
        return null;
    }

    public static Vector executeQuery(String query, int start, int count, boolean single, DBConnection connection) {
        return null;
    }

    public static int executeStatement(String statement) {
        return 0;
    }
}
