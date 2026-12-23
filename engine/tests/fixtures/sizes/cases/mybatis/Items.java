package cases.mybatis;

import java.util.List;
import org.apache.ibatis.annotations.Select;
import org.apache.ibatis.session.RowBounds;

public interface Items {
    @Select("select name from item")
    List<String> all();

    @Select("select name from item limit 3")
    List<String> three();

    @Select("select name from item order by ${column}")
    List<String> sorted(String column);

    List<String> fromXml();

    List<String> limitedByFragment();

    List<String> byIds(List<Integer> ids);

    List<String> bounded(RowBounds bounds);

    List<String> byExample(ItemExample example);
}
