package slick.jdbc;

import scala.collection.Seq;
import scala.runtime.BoxedUnit;

public class SQLActionBuilder {
    public SQLActionBuilder(Seq<Object> queryParts, SetParameter<BoxedUnit> unitPConv) {
    }

    public SQLActionBuilder stripMargin() {
        return this;
    }
}
