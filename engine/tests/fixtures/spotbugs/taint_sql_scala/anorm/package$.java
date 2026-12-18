package anorm;

public class package$ {
    public static final package$ MODULE$ = new package$();

    public native SqlQuery SQL(String statement);

    public native SimpleSql<Row> sqlToSimple(SqlQuery query);
}
