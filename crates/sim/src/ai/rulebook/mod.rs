mod field;
mod foes;
mod party;
mod terms;

use super::condition::Condition;
use field::{LATE_RULES, SKILLED_FOE_RULES};
use foes::FOE_RULES;
use party::{ALLY_RULES, OTHER_RULES, OWN_RULES};
use terms::Rule;

pub(super) const fn find(id: u16) -> Option<Condition> {
    let mut books: &[&[Rule]] = &[
        OWN_RULES,
        OTHER_RULES,
        ALLY_RULES,
        FOE_RULES,
        SKILLED_FOE_RULES,
        LATE_RULES,
    ];
    while let [book, rest @ ..] = books {
        let mut rules = *book;
        while let [(known, condition), next @ ..] = rules {
            if *known == id {
                return Some(*condition);
            }
            rules = next;
        }
        books = rest;
    }
    None
}
