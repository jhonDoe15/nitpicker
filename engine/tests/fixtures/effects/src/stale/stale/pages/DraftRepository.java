package stale.pages;

import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.CrudRepository;

public interface DraftRepository extends CrudRepository<Draft, Long> {
    @Modifying
    @Query("update Draft d set d.title = ?2 where d.id = ?1")
    int rename(Long id, String title);
}
