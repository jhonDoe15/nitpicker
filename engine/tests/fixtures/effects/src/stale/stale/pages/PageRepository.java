package stale.pages;

import java.util.Optional;
import org.springframework.cache.annotation.Cacheable;
import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.NativeQuery;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.jpa.repository.QueryHints;
import org.springframework.data.repository.CrudRepository;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;

public interface PageRepository extends CrudRepository<Page, Long> {
    @QueryHints
    @Query("select p from Page p where p.id = ?1")
    Page readAgain(Long id);

    @Cacheable("pages")
    @Query("select p from Page p where p.id = ?1")
    Page cached(Long id);

    @Transactional(propagation = Propagation.REQUIRES_NEW)
    @Query("select p from Page p where p.id = ?1")
    Page apart(Long id);

    @Modifying
    @Query("update Page p set p.title = ?2 where p.id = ?1")
    int rename(Long id, String title);

    @Modifying
    @Query("update Page p set p.title = ?2, p.text = ?3 where p.id = ?1")
    int rewrite(Long id, String title, String text);

    @Modifying
    @NativeQuery("update page set title = ?2 where id = ?1")
    int renameRow(Long id, String title);

    @Modifying(clearAutomatically = true)
    @Query("update Page p set p.title = ?2 where p.id = ?1")
    int renameAndClear(Long id, String title);

    default Page need(Long id) {
        return findById(id).orElseThrow();
    }

    default int renameFresh(Long id, String title) {
        return renameAndClear(id, title);
    }
}
