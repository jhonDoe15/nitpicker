package org.springframework.data.repository;

public interface Repository<T, I> {
    Iterable<T> saveAll(Iterable<T> rows);

    void deleteAll(Iterable<T> rows);
}
