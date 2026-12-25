package org.springframework.data.repository;

public interface Repository<T, I> {
    T save(T row);

    void delete(T row);
}
