package shop;

import org.springframework.data.mongodb.repository.MongoRepository;

public interface VersionedPages extends MongoRepository<VersionedPage, Long> {}
