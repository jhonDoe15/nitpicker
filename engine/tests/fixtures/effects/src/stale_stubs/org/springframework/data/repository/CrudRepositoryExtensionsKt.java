package org.springframework.data.repository;

public final class CrudRepositoryExtensionsKt {
    private CrudRepositoryExtensionsKt() {}

    public static <T, I> T findByIdOrNull(CrudRepository<T, I> repository, I id) {
        return repository.findById(id).orElse(null);
    }
}
