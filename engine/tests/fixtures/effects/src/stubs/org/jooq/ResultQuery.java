package org.jooq;

import java.util.List;

public interface ResultQuery extends Query {
    ResultQuery fetchSize(int rows);

    List<?> fetch();
}
