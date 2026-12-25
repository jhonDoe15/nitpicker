package shop;

import org.springframework.data.mongodb.repository.MongoRepository;

public interface Pages extends MongoRepository<Page, Long> {}
