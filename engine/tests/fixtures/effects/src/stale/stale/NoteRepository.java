package stale;

import java.util.List;
import java.util.Optional;
import org.springframework.data.jpa.repository.Lock;
import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.CrudRepository;
import org.springframework.data.repository.query.Param;

public interface NoteRepository extends CrudRepository<Note, Long> {
    Optional<Note> findByTitle(String title);

    Optional<Note> findByIdAndOpenTrue(Long id);

    Optional<Note> findByIdOrTitle(Long id, String title);

    Optional<NoteView> findViewById(Long id);

    List<Note> findByOwner(String owner);

    @Lock
    @Query("select n from Note n where n.id = :id")
    Optional<Note> findByIdAndOwnerNotNull(@Param("id") Long id);

    @Modifying
    @Query("UPDATE Note n SET n.title = :title WHERE n.id = :id AND n.open = true")
    int rename(@Param("id") Long id, @Param("title") String title);

    @Modifying
    @Query("update Note set votes = votes + 1 where id = ?1")
    int vote(Long id);

    @Modifying
    @Query(value = "update notes set state_code = ?2 where id = ?1", nativeQuery = true)
    int move(Long id, String state);

    @Modifying(clearAutomatically = true)
    @Query("update Note n set n.title = :title where n.id = :id")
    int renameAndClear(@Param("id") Long id, @Param("title") String title);

    @Modifying
    @Query("update Note n set n.open = false where n.owner = :owner and n.id <> :id")
    int closeOthers(@Param("owner") String owner, @Param("id") Long id);

    @Modifying
    @Query("update Note n set n.open = false where n.id = :id or n.owner = :owner")
    int closeEither(@Param("id") Long id, @Param("owner") String owner);

    @Modifying
    @Query("update Tag t set t.title = :title where t.id = :id")
    int renameTag(@Param("id") Long id, @Param("title") String title);

    @Modifying
    @Query(value = "insert into notes (id, title) values (?1, ?2) on conflict do nothing", nativeQuery = true)
    int insertMissing(Long id, String title);
}
