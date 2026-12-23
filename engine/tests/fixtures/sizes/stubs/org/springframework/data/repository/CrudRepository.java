package org.springframework.data.repository;

import java.util.List;

public interface CrudRepository<T, I> extends Repository<T, I> {
    List<T> findAll();

    List<T> findAllById(Iterable<I> ids);
}
