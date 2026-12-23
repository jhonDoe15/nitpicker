package com.github.pagehelper;

public final class PageHelper {
    private static int pending;

    private PageHelper() {}

    public static void startPage(int page, int size) {
        pending = size;
    }

    public static int take(int rows) {
        int limit = pending == 0 ? rows : Math.min(pending, rows);
        pending = 0;
        return limit;
    }
}
