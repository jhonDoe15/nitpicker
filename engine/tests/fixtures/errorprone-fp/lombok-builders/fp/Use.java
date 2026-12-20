package fp;

class Use {
  Page build(String name, Page.PageBuilder builder, Chained chained, Page page, Plain plain) {
    builder.title(name);
    builder.size(10);
    builder.build();
    chained.setName(name);
    page.withTitle(name);
    plain.rename(name);
    page.with_under(name);
    return builder.build();
  }
}
