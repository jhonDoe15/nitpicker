use super::summary::{Member, Names, Reference, Settings, Summary, Symbol, Type};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Default)]
pub struct Module {
    pub needs: Vec<String>,
    pub published: Option<bool>,
    pub types: Vec<Type>,
    pub references: Vec<Reference>,
    pub named: HashSet<Symbol>,
    pub mentioned: HashMap<(Symbol, Symbol), u8>,
    pub settings: Settings,
    pub problems: Vec<String>,
}

#[derive(Default)]
pub struct Index {
    pub names: Names,
    pub modules: BTreeMap<String, Module>,
}

impl Index {
    pub fn add(&mut self, id: String, needs: Vec<String>, published: Option<bool>, summary: Summary) {
        let Summary {
            names: own,
            types,
            references,
            named,
            mentioned,
            settings,
            problems,
        } = summary;
        let names = &mut self.names;
        let mut moved = |symbol: Symbol| names.intern(own.text(symbol));
        let types = types
            .into_iter()
            .map(|found| Type {
                name: moved(found.name),
                supertypes: found.supertypes.into_iter().map(&mut moved).collect(),
                annotations: found.annotations.into_iter().map(&mut moved).collect(),
                enclosing: found.enclosing.map(&mut moved),
                bridges: found
                    .bridges
                    .into_iter()
                    .map(|(bridge, target)| (moved(bridge), moved(target)))
                    .collect(),
                members: found
                    .members
                    .into_iter()
                    .map(|member| Member {
                        name: moved(member.name),
                        annotations: member.annotations.into_iter().map(&mut moved).collect(),
                        ..member
                    })
                    .collect(),
                ..found
            })
            .collect();
        let mut references: Vec<Reference> = references
            .into_iter()
            .map(|found| Reference {
                target: moved(found.target),
                from: moved(found.from),
                kind: found.kind,
            })
            .collect();
        references.sort_unstable();
        references.shrink_to_fit();
        let named = named.into_iter().map(&mut moved).collect();
        let mentioned = mentioned
            .into_iter()
            .map(|((word, file), count)| ((moved(word), moved(file)), count))
            .collect();
        let settings = settings.moved(&own, names);
        self.modules.insert(
            id,
            Module {
                needs,
                published,
                types,
                references,
                named,
                mentioned,
                settings,
                problems,
            },
        );
    }

    pub fn forget(&mut self, id: &str) {
        self.modules.remove(id);
    }
}

impl Module {
    pub fn bytes(&self) -> [usize; 4] {
        let list = |symbols: &Vec<Symbol>| symbols.len() * size_of::<Symbol>();
        let types = self.types.iter().map(|found| {
            let source = found.source.as_ref().map_or(0, |path| path.as_os_str().len());
            size_of::<Type>() + list(&found.supertypes) + list(&found.annotations) + source
        });
        let members = self.types.iter().flat_map(|found| &found.members);
        [
            types.sum(),
            members
                .map(|member| size_of::<Member>() + list(&member.annotations))
                .sum(),
            self.references.len() * size_of::<Reference>(),
            self.named.len() * size_of::<Symbol>()
                + self.mentioned.len() * size_of::<(Symbol, Symbol, u8)>()
                + self.settings.bytes(),
        ]
    }
}
