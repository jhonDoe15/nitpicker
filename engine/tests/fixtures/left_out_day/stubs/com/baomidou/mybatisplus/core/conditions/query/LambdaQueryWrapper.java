package com.baomidou.mybatisplus.core.conditions.query;

import com.baomidou.mybatisplus.core.conditions.AbstractWrapper;
import com.baomidou.mybatisplus.core.toolkit.support.SFunction;

public class LambdaQueryWrapper<T> extends AbstractWrapper<T, SFunction<T, ?>, LambdaQueryWrapper<T>> {
    public LambdaQueryWrapper<T> between(SFunction<T, ?> column, Object low, Object high) {
        return this;
    }

    public LambdaQueryWrapper<T> ge(SFunction<T, ?> column, Object low) {
        return this;
    }

    public LambdaQueryWrapper<T> le(SFunction<T, ?> column, Object high) {
        return this;
    }

    public LambdaQueryWrapper<T> lt(SFunction<T, ?> column, Object high) {
        return this;
    }
}
