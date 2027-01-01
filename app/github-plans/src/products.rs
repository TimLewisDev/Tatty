//! The products that the person has added on this device. Each has a name, the
//! repository with its plans and the one with its code.

use std::io;

use serde::{Deserialize, Serialize};

use crate::{Problem, PLANS_ENDING};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Product {
    pub name: String,
    /// The repository with its plans, as "owner/name".
    pub plans: String,
    /// The one with its code. Only empty on a device from before there were products.
    pub code: Option<String>,
}

/// What is kept: whose products these are, and the products by name.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Products {
    pub account: u64,
    pub products: Vec<Product>,
}

/// Why a product was neither added nor changed.
#[derive(Debug)]
pub enum ProductProblem {
    NoName,
    /// Another product has this name.
    NameUsed(String),
    /// The plans belong to the product with this name already.
    PlansUsed(String),
    /// The name of the repository doesn't end as it has to.
    NotPlans,
    /// Not of the form "owner/name".
    NotCode,
    /// Tatty can't read this code repository.
    CodeUnreadable(String),
    /// There is no such product on this device.
    Missing,
    Other(Problem),
}

impl From<Problem> for ProductProblem {
    fn from(problem: Problem) -> Self {
        Self::Other(problem)
    }
}

impl From<io::Error> for ProductProblem {
    fn from(error: io::Error) -> Self {
        Self::Other(error.into())
    }
}

/// The name that a product gets if the person chooses no other one:
/// `acme/recipe-app-plans` holds the plans of "Recipe app".
pub fn suggested_name(plans: &str) -> String {
    let repository = plans.rsplit('/').next().unwrap_or(plans);
    let name = without_ending(repository).replace(['-', '_'], " ");
    let mut letters = name.trim().chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => repository.into(),
    }
}

/// Where the code is if it is named like the plans: `acme/recipe-app` for
/// `acme/recipe-app-plans`.
pub(crate) fn suggested_code(plans: &str) -> &str {
    without_ending(plans)
}

/// Whether the name of this repository is one for plans.
pub(crate) fn holds_plans(repository: &str) -> bool {
    without_ending(repository).len() < repository.len()
}

fn without_ending(repository: &str) -> &str {
    let split = repository.len().checked_sub(PLANS_ENDING.len());
    match split.and_then(|at| repository.split_at_checked(at)) {
        Some((before, ending)) if ending.eq_ignore_ascii_case(PLANS_ENDING) => before,
        _ => repository,
    }
}

/// Whether two names stand for the same. Capitals make no difference.
pub(crate) fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

/// A product as it can be kept, if it keeps the rules beside these `others`.
pub(crate) fn checked(product: &Product, others: &[Product]) -> Result<Product, ProductProblem> {
    let product = Product {
        name: product.name.trim().into(),
        plans: product.plans.trim().into(),
        code: product.code.as_ref().map(|code| code.trim().into()),
    };
    if product.name.is_empty() {
        return Err(ProductProblem::NoName);
    }
    if let Some(other) = others.iter().find(|other| same(&other.name, &product.name)) {
        return Err(ProductProblem::NameUsed(other.name.clone()));
    }
    if let Some(other) = others
        .iter()
        .find(|other| same(&other.plans, &product.plans))
    {
        return Err(ProductProblem::PlansUsed(other.name.clone()));
    }
    if !is_repository(&product.plans) || !holds_plans(&product.plans) {
        return Err(ProductProblem::NotPlans);
    }
    if !product.code.as_deref().is_some_and(is_repository) {
        return Err(ProductProblem::NotCode);
    }
    Ok(product)
}

/// Whether this has the form "owner/name". It becomes a part of an address, so nothing
/// else may pass.
fn is_repository(text: &str) -> bool {
    let fits = |part: &str| {
        !matches!(part, "" | "." | "..")
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    text.split_once('/')
        .is_some_and(|(owner, name)| fits(owner) && fits(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(name: &str, plans: &str, code: &str) -> Product {
        Product {
            name: name.into(),
            plans: plans.into(),
            code: Some(code.into()),
        }
    }

    #[test]
    fn a_name_is_made_from_the_plans_repository() {
        for (plans, name) in [
            ("acme/recipe-app-plans", "Recipe app"),
            ("acme/Garden_Shed-Plans", "Garden Shed"),
            ("acme/übung-plans", "Übung"),
            ("acme/-plans", "-plans"),
        ] {
            assert_eq!(suggested_name(plans), name);
        }
        assert_eq!(suggested_code("acme/recipe-app-plans"), "acme/recipe-app");
    }

    #[test]
    fn a_product_keeps_the_rules() {
        let others = [product("Garden", "acme/garden-plans", "acme/garden")];
        let check = |name, plans, code| checked(&product(name, plans, code), &others);
        assert_eq!(
            check(" Kitchen ", "sam/kitchen-Plans", " acme/garden ").unwrap(),
            product("Kitchen", "sam/kitchen-Plans", "acme/garden")
        );

        let plans = "sam/kitchen-plans";
        let code = "sam/kitchen";
        assert!(matches!(
            check(" ", plans, code),
            Err(ProductProblem::NoName)
        ));
        assert!(matches!(
            check("gARDEN ", plans, code),
            Err(ProductProblem::NameUsed(name)) if name == "Garden"
        ));
        assert!(matches!(
            check("Shed", "Acme/Garden-plans", code),
            Err(ProductProblem::PlansUsed(name)) if name == "Garden"
        ));
        for plans in ["sam/kitchen", "kitchen-plans", "sam/plans"] {
            let result = check("Kitchen", plans, code);
            assert!(matches!(result, Err(ProductProblem::NotPlans)), "{plans}");
        }
        for code in [
            "", "kitchen", "sam/", "a/b/c", "sam/..", "sam/a?b", "sam/a b",
        ] {
            let result = check("Kitchen", plans, code);
            assert!(matches!(result, Err(ProductProblem::NotCode)), "{code}");
        }
        let without = Product {
            code: None,
            ..product("Kitchen", plans, code)
        };
        assert!(matches!(
            checked(&without, &others),
            Err(ProductProblem::NotCode)
        ));
    }
}
