package com.baomidou.mybatisplus.core.conditions;

import java.util.function.Consumer;

@SuppressWarnings("unchecked")
public abstract class AbstractWrapper<T, R, Children extends AbstractWrapper<T, R, Children>> extends Wrapper<T> {
    public Children or() {
        return (Children) this;
    }

    public Children not(Consumer<Children> part) {
        return (Children) this;
    }
}
