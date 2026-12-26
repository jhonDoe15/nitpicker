use super::resolve::Index;
use super::{Field, Ty};

pub struct Sides<'i, 's> {
    pub index: &'i Index<'s>,
    pub exact: bool,
}

impl Sides<'_, '_> {
    fn members(&self, ty: &Ty, depth: usize, out: &mut Vec<Ty>) {
        match ty {
            Ty::Union(members) => members.iter().for_each(|member| self.members(member, depth, out)),
            Ty::Named(key) if depth < 4 => match self.index.alias(key) {
                Some(alias @ (Ty::Union(_) | Ty::Elements(_) | Ty::Literal(_) | Ty::Word(_))) => {
                    self.members(&alias, depth + 1, out);
                }
                _ => out.push(ty.clone()),
            },
            _ => out.push(ty.clone()),
        }
    }

    fn listed(&self, ty: &Ty) -> Vec<Ty> {
        let mut out = Vec::new();
        self.members(ty, 0, &mut out);
        out
    }

    fn equal(&self, left: &[Ty], right: &[Ty]) -> bool {
        left.iter().all(|one| right.iter().any(|other| self.member(one, other)))
            && right.iter().all(|other| left.iter().any(|one| self.member(one, other)))
    }

    fn member(&self, inferred: &Ty, written: &Ty) -> bool {
        match (inferred, written) {
            (Ty::Inferred(schema), Ty::Named(name)) => {
                matches!(self.index.alias(name), Some(Ty::Inferred(of)) if of == *schema)
            }
            (Ty::Elements(values), Ty::Named(name)) => values == name,
            (Ty::Array(one), Ty::Array(other)) | (Ty::Record(one), Ty::Record(other)) => {
                self.equal(&self.listed(one), &self.listed(other))
            }
            (Ty::Object(one), Ty::Object(other)) => self.fields(one, other),
            _ => inferred == written,
        }
    }

    fn field(&self, inferred: &Field, written: &Field) -> bool {
        if inferred.name != written.name || inferred.optional != written.optional {
            return false;
        }
        let (mut left, mut right) = (self.listed(&inferred.ty), self.listed(&written.ty));
        let referenced = |ty: &Ty| matches!(ty, Ty::Inferred(schema) if !self.index.required(schema));
        if !inferred.optional && left.iter().any(referenced) {
            return false;
        }
        if inferred.optional {
            let undefined = Ty::Word("undefined");
            if self.exact && !right.contains(&undefined) {
                return false;
            }
            left.retain(|ty| *ty != undefined);
            right.retain(|ty| *ty != undefined);
        }
        self.equal(&left, &right)
    }

    pub fn fields(&self, inferred: &[Field], written: &[Field]) -> bool {
        inferred.len() == written.len()
            && inferred
                .iter()
                .all(|field| written.iter().any(|other| self.field(field, other)))
    }
}
