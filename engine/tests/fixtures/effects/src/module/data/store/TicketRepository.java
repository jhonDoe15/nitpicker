package data.store;

import data.model.Ticket;
import java.util.List;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.CrudRepository;

public interface TicketRepository extends CrudRepository<Ticket, Long> {
    @Query("select t from Ticket t where t.deleted = false")
    List<Ticket> findOpen();

    @Query("select t from Ticket t where t.deleted = false and t.title = ?1")
    List<Ticket> findOpenByTitle(String title);

    List<Ticket> findByTitleAndDeletedFalse(String title);

    List<Ticket> findByIdAndDeletedFalse(Long id);

    @Query("select t from Ticket t where t.title = ?1")
    List<Ticket> findAnyByTitle(String title);
}
