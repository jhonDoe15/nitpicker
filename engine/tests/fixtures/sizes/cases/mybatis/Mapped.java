package cases.mybatis;

import com.github.pagehelper.PageHelper;
import com.github.pagehelper.PageRowBounds;
import java.util.List;
import org.apache.ibatis.session.RowBounds;
import org.springframework.web.bind.annotation.GetMapping;

public final class Mapped {
    private final Items items;

    public Mapped(Items items) {
        this.items = items;
    }

    @GetMapping
    public List<String> annotated() {
        return items.all();
    }

    @GetMapping
    public List<String> xml() {
        return items.fromXml();
    }

    @GetMapping
    public List<String> limitInText() {
        return items.three();
    }

    @GetMapping
    public List<String> substituted() {
        return items.sorted("name limit 3");
    }

    @GetMapping
    public List<String> limitInFragment() {
        return items.limitedByFragment();
    }

    @GetMapping
    public List<String> askedIds() {
        return items.byIds(List.of(1, 2));
    }

    @GetMapping
    public List<String> rowBounds() {
        return items.bounded(new RowBounds(3));
    }

    @GetMapping
    public List<String> paged() {
        PageHelper.startPage(1, 5);
        return items.all();
    }

    @GetMapping
    public List<String> pagedAbove() {
        PageHelper.startPage(1, 5);
        return loaded();
    }

    private List<String> loaded() {
        return items.fromXml();
    }

    public List<String> calledFromElsewhere() {
        return items.all();
    }

    @GetMapping
    public List<String> example() {
        ItemExample example = new ItemExample();
        example.createCriteria().andNameLike("a%");
        example.setOrderByClause("name desc");
        return items.byExample(example);
    }

    @GetMapping
    public List<String> distinctAsked() {
        ItemExample example = new ItemExample();
        example.setDistinct(true);
        return items.byExample(example);
    }

    @GetMapping
    public List<String> narrowedByHelper() {
        ItemExample example = new ItemExample();
        narrow(example);
        return items.byExample(example);
    }

    @GetMapping
    public List<String> criteriaHanded() {
        ItemExample example = new ItemExample();
        fill(example.createCriteria());
        return items.byExample(example);
    }

    @GetMapping
    public List<String> byId() {
        return items.byId(1);
    }

    @GetMapping
    public List<String> everyId() {
        return items.maybeId(null);
    }

    @GetMapping
    public List<String> someId() {
        return items.maybeId(1L);
    }

    @GetMapping
    public List<String> windowed() {
        return items.ranked();
    }

    @GetMapping
    public List<String> pageBounds() {
        return items.pageBounds(new PageRowBounds(0, 3));
    }

    @GetMapping
    public List<String> wrapped() {
        return items.wrapped(new Items.Wanted(List.of(1, 2)));
    }

    public List<String> exampleFromCaller(ItemExample example) {
        return items.byExample(example);
    }

    private void narrow(ItemExample example) {
        example.createCriteria().andIdIn(List.of(1, 2));
    }

    private void fill(ItemExample.Criteria criteria) {
        criteria.andIdIn(List.of(1, 2));
    }
}
