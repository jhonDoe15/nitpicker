package org.apache.ibatis.session;

public class RowBounds {
    private final int limit;

    public RowBounds(int limit) {
        this.limit = limit;
    }

    public int limit() {
        return limit;
    }
}
