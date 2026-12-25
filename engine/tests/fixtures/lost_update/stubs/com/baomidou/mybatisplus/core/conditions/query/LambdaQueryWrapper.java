package com.baomidou.mybatisplus.core.conditions.query;

import com.baomidou.mybatisplus.core.conditions.Wrapper;
import com.baomidou.mybatisplus.core.toolkit.support.SFunction;

public class LambdaQueryWrapper<T> extends Wrapper<T> {
    public LambdaQueryWrapper<T> eq(SFunction<T, ?> column, Object value) {
        return this;
    }

    public LambdaQueryWrapper<T> last(String sql) {
        return this;
    }
}
