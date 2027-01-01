package shop;

import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.support.SimpleJpaRepository;
import org.springframework.data.mongodb.repository.MongoRepository;
import org.springframework.data.repository.CrudRepository;

class Tag {
    private Long id;

    Long getId() {
        return id;
    }
}

class NotDeleted extends RuntimeException {}

interface Tags extends JpaRepository<Tag, Long> {}

interface Labels extends JpaRepository<Tag, Long> {
    @Override
    void deleteById(Long id);
}

interface Products extends CrudRepository<Tag, Integer> {}

interface Notes extends MongoRepository<Tag, Long> {}

interface Audited<ID> {
    void deleteById(ID id);
}

class AuditedImpl implements Audited<Long> {
    public void deleteById(Long id) {
        throw new org.springframework.dao.EmptyResultDataAccessException(1);
    }
}

interface Audits extends JpaRepository<Tag, Long>, Audited<Long> {}

class Files {
    void deleteById(Long id) {}
}
