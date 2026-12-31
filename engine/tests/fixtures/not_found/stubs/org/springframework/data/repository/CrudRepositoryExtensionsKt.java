package org.springframework.data.repository;

public final class CrudRepositoryExtensionsKt {
    public static <T, ID> T findByIdOrNull(CrudRepository<T, ID> repository, ID id) {
        return repository.findById(id).orElse(null);
    }
}
