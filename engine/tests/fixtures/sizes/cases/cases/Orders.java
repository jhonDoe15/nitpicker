package cases;

import java.util.List;
import org.springframework.data.domain.Pageable;
import org.springframework.data.repository.CrudRepository;

public interface Orders extends CrudRepository<String, Integer> {
    List<String> findByOwner(String owner);

    List<String> findTop3ByOwner(String owner);

    List<String> findByOwner(String owner, Pageable page);
}
