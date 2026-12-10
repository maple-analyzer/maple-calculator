//! One case, solved: each strategy's reset set and expectations, computed once.

use crate::data::Tables;
use crate::game::{Case, CaseError, Model};
use crate::strategy::{KINDS, Kind, Outcome, Policy, solve};

#[derive(Debug, Clone)]
pub struct Solved {
    pub model: Model,
    /// In the order of `KINDS`.
    pub strategies: [(Policy, Outcome); 3],
}

impl Solved {
    pub fn new(tables: &Tables, case: Case) -> Result<Solved, CaseError> {
        let model = Model::new(tables, case)?;
        let strategies = KINDS.map(|kind| solve(&model, kind));
        Ok(Solved { model, strategies })
    }

    pub fn outcome(&self, kind: Kind) -> &Outcome {
        &self.strategies[kind as usize].1
    }
}
