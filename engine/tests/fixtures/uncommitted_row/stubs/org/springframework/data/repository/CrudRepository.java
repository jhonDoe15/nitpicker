package org.springframework.data.repository;

import java.util.Optional;

public interface CrudRepository<T, I> extends Repository<T, I> {
    <S extends T> S save(S entity);

    Optional<T> findById(I id);

    boolean existsById(I id);

    T getReferenceById(I id);
}
