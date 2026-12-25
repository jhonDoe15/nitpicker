package notes;

import org.springframework.data.mongodb.repository.MongoRepository;

/** Its documents are not part of the transaction of the relational database. */
public interface Notes extends MongoRepository<Note, String> {}
