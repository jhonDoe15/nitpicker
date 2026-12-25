package org.springframework.data.jpa.repository;

import java.util.List;
import org.springframework.data.jpa.domain.Specification;

public interface JpaSpecificationExecutor<T> {
    List<T> findAll(Specification<T> filter);
}
