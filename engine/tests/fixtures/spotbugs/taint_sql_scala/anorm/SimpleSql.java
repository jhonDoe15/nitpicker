package anorm;

import java.sql.Connection;

public class SimpleSql<T> {
    public boolean execute(Connection connection) {
        return false;
    }

    public int executeUpdate(Connection connection) throws java.sql.SQLException {
        return 0;
    }

    public <A> A executeInsert(ResultSetParser<A> parser, Connection connection) {
        return null;
    }

    public SqlQueryResult executeQuery(Connection connection) {
        return null;
    }

    public <R> R as(ResultSetParser<R> parser, Connection connection) {
        return null;
    }

    public native SimpleSql<T> on(scala.collection.Seq<NamedParameter> parameters);

    public java.sql.ResultSet unsafeResultSet(Connection connection) {
        return null;
    }
}
