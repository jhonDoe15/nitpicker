package com.baomidou.mybatisplus.core.conditions.update;

import com.baomidou.mybatisplus.core.conditions.Wrapper;
import com.baomidou.mybatisplus.core.toolkit.support.SFunction;

public class LambdaUpdateWrapper<T> extends Wrapper<T> {
    public LambdaUpdateWrapper<T> eq(SFunction<T, ?> column, Object value) {
        return this;
    }

    public LambdaUpdateWrapper<T> set(SFunction<T, ?> column, Object value) {
        return this;
    }

    public LambdaUpdateWrapper<T> setSql(String sql, Object... arguments) {
        return this;
    }
}
