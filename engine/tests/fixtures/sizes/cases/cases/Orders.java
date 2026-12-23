package cases;

import java.util.List;
import org.springframework.data.domain.Pageable;
import org.springframework.data.repository.CrudRepository;

public interface Orders extends CrudRepository<String, Integer> {
    List<String> findByOwner(String owner);

    List<String> findByFirstName(String name);

    List<String> findByIdIn(List<Integer> ids);

    List<String> findAllTopLevelByOwner(String owner);

    default List<String> findLatest() {
        return findAll().stream().limit(3).toList();
    }

    List<String> findTop3ByOwner(String owner);

    List<String> findByOwner(String owner, Pageable page);
}
