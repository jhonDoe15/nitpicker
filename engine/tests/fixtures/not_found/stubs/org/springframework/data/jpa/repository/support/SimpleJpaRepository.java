package org.springframework.data.jpa.repository.support;

import java.util.Optional;
import org.springframework.data.jpa.repository.JpaRepository;

public class SimpleJpaRepository<T, ID> implements JpaRepository<T, ID> {
    public <S extends T> S save(S entity) {
        return entity;
    }

    public Optional<T> findById(ID id) {
        return Optional.empty();
    }

    public boolean existsById(ID id) {
        return false;
    }

    public void deleteById(ID id) {}

    public void flush() {}
}
