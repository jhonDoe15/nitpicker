package org.springframework.data.repository;

import java.util.Optional;

public interface CrudRepository<T, I> extends Repository<T, I> {
    Optional<T> findById(I id);

    T getReferenceById(I id);

    <S extends T> S save(S entity);

    void delete(T entity);
}
