package com.github.pagehelper;

import org.apache.ibatis.session.RowBounds;

public class PageRowBounds extends RowBounds {
    public PageRowBounds(int offset, int limit) {
        super(limit);
    }
}
