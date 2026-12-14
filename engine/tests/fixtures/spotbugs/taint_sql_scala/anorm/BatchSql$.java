package anorm;

import scala.collection.Seq;

public class BatchSql$ {
    public static final BatchSql$ MODULE$ = new BatchSql$();

    public native BatchSql apply(String sql, Seq<NamedParameter> first, Seq<Seq<NamedParameter>> other);
}
