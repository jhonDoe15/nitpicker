package org.springframework.data.repository;

import java.util.List;

public interface CrudRepository<T, I> extends Repository<T, I> {
    T save(T entity);

    List<T> saveAll(Iterable<T> entities);

    T findById(I id);

    List<T> findAll();

    long count();

    void delete(T entity);

    void deleteAll(Iterable<T> entities);
}
