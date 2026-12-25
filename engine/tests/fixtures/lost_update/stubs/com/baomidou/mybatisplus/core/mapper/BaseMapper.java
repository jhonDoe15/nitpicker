package com.baomidou.mybatisplus.core.mapper;

import com.baomidou.mybatisplus.core.conditions.Wrapper;
import java.io.Serializable;

public interface BaseMapper<T> {
    T selectById(Serializable id);

    T selectOne(Wrapper<T> query);

    int updateById(T row);

    int update(T row, Wrapper<T> change);
}
