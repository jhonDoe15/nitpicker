package p;

import anorm.BatchSql$;
import anorm.NamedParameter;
import anorm.SimpleSql;
import anorm.package$;
import java.sql.Connection;
import javax.servlet.http.HttpServletRequest;
import scala.collection.Seq;
import scala.runtime.BoxedUnit;
import slick.jdbc.SQLActionBuilder;
import slick.jdbc.SetParameter;

public class S {
    Object slick(HttpServletRequest request, Seq<Object> held, SetParameter<BoxedUnit> unit) {
        new SQLActionBuilder(held, unit);
        new SQLActionBuilder((Seq<Object>) scala.collection.Seq$.MODULE$.apply(
            scala.Predef$.MODULE$.wrapRefArray(new Object[] {"select 1"})), unit);
        new SQLActionBuilder((Seq<Object>) scala.collection.Seq$.MODULE$.apply(
            scala.Predef$.MODULE$.wrapRefArray(new Object[] {"select ", request.getParameter("a")})), unit);
        new SQLActionBuilder(scala.Predef$.MODULE$.wrapRefArray(new Object[] {request.getParameter("a")}), unit);
        new SQLActionBuilder((Seq<Object>) scala.collection.immutable.List$.MODULE$.apply(
            scala.Predef$.MODULE$.wrapRefArray(new Object[] {"select 1"})), unit);
        return new SQLActionBuilder(null, unit).stripMargin();
    }

    static class Built extends SQLActionBuilder {
        Built(Seq<Object> parts) {
            super(parts, null);
        }
    }

    Object built(Seq<Object> parts) {
        return new Built(parts);
    }

    boolean anorm(HttpServletRequest request, Connection connection, String sql) {
        package$.MODULE$.sqlToSimple(package$.MODULE$.SQL("select 1")).execute(connection);
        package$.MODULE$.sqlToSimple(package$.MODULE$.SQL(request.getParameter("q"))).execute(connection);
        package$.MODULE$.sqlToSimple(package$.MODULE$.SQL(sql)).executeQuery(connection);
        return package$.MODULE$.sqlToSimple(package$.MODULE$.SQL(request.getParameter("q"))).unsafeResultSet(connection)
            != null;
    }

    int held(SimpleSql<?> query, Connection connection, Seq<NamedParameter> parameters) throws Exception {
        query.as(null, connection);
        query.executeInsert(null, connection);
        package$.MODULE$.sqlToSimple(package$.MODULE$.SQL("select 1")).on(parameters).execute(connection);
        SimpleSql<?> constant = package$.MODULE$.sqlToSimple(package$.MODULE$.SQL("delete"));
        constant.executeUpdate(connection);
        return query.executeUpdate(connection);
    }

    Object batch(HttpServletRequest request, Seq<NamedParameter> first, Seq<Seq<NamedParameter>> other) {
        BatchSql$.MODULE$.apply("insert", first, other);
        return BatchSql$.MODULE$.apply(request.getParameter("q"), first, other);
    }
}
