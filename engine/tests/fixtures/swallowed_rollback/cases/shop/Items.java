package shop;

import java.util.Optional;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.Query;

public interface Items extends JpaRepository<Item, Long> {
    Optional<Item> findByCode(String code);

    @Modifying
    @Query("update Item i set i.code = :code where i.price = :price")
    int recode(String code, int price);
}
