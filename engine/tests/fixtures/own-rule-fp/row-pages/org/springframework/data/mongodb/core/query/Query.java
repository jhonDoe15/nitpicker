package org.springframework.data.mongodb.core.query;

import org.springframework.data.domain.Pageable;
import org.springframework.data.domain.Sort;

public class Query {
    public static native Query query(Object criteria);

    public native Query with(Sort sort);

    public native Query with(Pageable paging);

    public native Query skip(long rows);

    public native Query limit(int rows);
}
