package com.baomidou.mybatisplus.core.mapper;

import com.baomidou.mybatisplus.core.conditions.Wrapper;
import java.util.List;

public interface BaseMapper<T> {
    int insert(T row);

    List<T> selectList(Wrapper<T> query);
}
