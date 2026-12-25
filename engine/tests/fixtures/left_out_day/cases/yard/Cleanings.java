package yard;

import java.time.LocalDateTime;
import java.util.List;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.JpaSpecificationExecutor;
import org.springframework.data.jpa.repository.Query;

public interface Cleanings extends JpaRepository<Cleaning, Long>, JpaSpecificationExecutor<Cleaning> {
    @Query("select distinct c.cleanerId from Cleaning c where c.doneAt < ?1 and c.cleanerId not in "
            + "(select d.cleanerId from Cleaning d where d.doneAt > ?1)")
    List<Long> cleanersNotSeenSince(LocalDateTime day);

    @Query("select c from Cleaning c where c.doneAt >= :from or c.doneAt <= :to")
    List<Cleaning> outside(LocalDateTime from, LocalDateTime to);

    @Query("select c from Cleaning c where (:from is null or c.doneAt >= :from) and (:to is null or c.doneAt <= :to)")
    List<Cleaning> search(LocalDateTime from, LocalDateTime to);

    @Query("select c from Cleaning c join Cleaning d on c.cleanerId = d.cleanerId "
            + "where c.doneAt between :from and :to and d.doneAt <= :to")
    List<Cleaning> repeated(LocalDateTime from, LocalDateTime to);

    @Query("select c from Cleaning c where c.doneAt >= :from and c.doneAt <= :to or c.doneAt >= :to")
    List<Cleaning> openEnded(LocalDateTime from, LocalDateTime to);

    List<Cleaning> findByPlannedForBetween(LocalDateTime from, LocalDateTime to);
}
