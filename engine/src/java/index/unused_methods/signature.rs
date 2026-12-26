pub struct Signature<'a> {
    pub name: &'a str,
    pub parameters: Vec<String>,
}

impl<'a> Signature<'a> {
    pub fn read(symbol: &'a str) -> Option<Signature<'a>> {
        let (_, member) = symbol.split_once('#')?;
        let (name, rest) = member.split_once('(')?;
        let (parameters, _) = rest.split_once(')')?;
        (!name.starts_with('<')).then(|| Signature {
            name,
            parameters: simple_types(parameters),
        })
    }

    pub fn shown(&self) -> String {
        format!("{}({})", self.name, self.parameters.join(", "))
    }
}

pub fn simple_types(descriptor: &str) -> Vec<String> {
    let (mut found, mut rest) = (Vec::new(), descriptor);
    while !rest.is_empty() {
        let element = rest.trim_start_matches('[');
        let dimensions = rest.len() - element.len();
        let length = if element.starts_with('L') {
            element.find(';').map_or(element.len(), |end| end + 1)
        } else {
            1
        };
        let simple = match &element[..length] {
            "B" => "byte",
            "C" => "char",
            "D" => "double",
            "F" => "float",
            "I" => "int",
            "J" => "long",
            "S" => "short",
            "Z" => "boolean",
            class => class.trim_end_matches(';').rsplit(['/', '$']).next().unwrap_or(class),
        };
        found.push(format!("{simple}{}", "[]".repeat(dimensions)));
        rest = &element[length..];
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_a_method_as_its_source_does() {
        let shown = |symbol| Signature::read(symbol).map(|found| found.shown());
        let text = shown("app/Shop#price(ILjava/util/Map$Entry;[[J[Ljava/lang/String;)V");
        assert_eq!(text.as_deref(), Some("price(int, Entry, long[][], String[])"));
        assert_eq!(shown("app/Shop#open()Z").as_deref(), Some("open()"));
        assert_eq!(shown("app/Shop#<init>()V"), None);
        assert_eq!(shown("app/Shop#count:I"), None);
    }
}
