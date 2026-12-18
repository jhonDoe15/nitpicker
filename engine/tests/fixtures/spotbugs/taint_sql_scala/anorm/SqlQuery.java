package anorm;

public interface SqlQuery {
    SqlQuery withQueryTimeout(scala.Option<Object> timeout);
}
