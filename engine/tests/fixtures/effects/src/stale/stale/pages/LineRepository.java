package stale.pages;

import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.Repository;

public interface LineRepository extends Repository<Line, Long> {
    @Query("select l from Line l where l.order = ?1 and l.product = ?2")
    Line line(Long order, Long product);

    @Modifying
    @Query("update Line l set l.amount = ?3 where l.order = ?1 and l.product = ?2")
    int count(Long order, Long product, int amount);
}
