//! One case, solved: each strategy's reset set and expectations, computed once.

use crate::chance::Within;
use crate::data::Tables;
use crate::game::{Case, CaseError, Model};
use crate::strategy::{KINDS, Kind, Outcome, Policy, Step, solve};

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

    /// Each strategy's chance of meeting the goal within a number of fragments, in `KINDS`
    /// order. Worked out on demand: the expectations do not need it.
    pub fn within(&self) -> [Within; 3] {
        self.strategies.each_ref().map(|(policy, _)| Within::new(&self.model, policy))
    }

    /// The optimal strategy as a table: a row per number of attempts a reset is allowed at
    /// (`reset_after` up to the round's last), a column per main level from 0.
    pub fn plan(&self) -> Vec<(usize, Vec<Step>)> {
        let (model, policy) = (&self.model, &self.strategies[Kind::Optimal as usize].0);
        (model.reset_after..model.attempts)
            .map(|n| (n, (0..=model.max_level).map(|main| policy.step(model, n, main)).collect()))
            .collect()
    }
}
