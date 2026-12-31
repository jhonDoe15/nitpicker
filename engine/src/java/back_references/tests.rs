use super::{request, snake_case};

#[test]
fn reads_the_request_and_refuses_anything_else() {
    let lines = ["source\t/a/A.java".to_owned(), "finding\t3\t/a/A.java".to_owned()];
    let read = request(&lines).expect("a request");
    assert_eq!(read.sources, ["/a/A.java"]);
    assert_eq!(read.findings, [(3, "/a/A.java".to_owned())]);
    assert!(request(&["other\tx".to_owned()]).is_none());
}

#[test]
fn names_the_default_table() {
    assert_eq!(snake_case("OrderLine2Item"), "Order_Line2_Item");
}
