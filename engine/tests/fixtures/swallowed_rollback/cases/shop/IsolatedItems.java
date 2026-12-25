package shop;

import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;

public interface IsolatedItems extends JpaRepository<Item, Long> {
    @Override
    @Transactional(propagation = Propagation.REQUIRES_NEW)
    <S extends Item> S save(S item);
}
