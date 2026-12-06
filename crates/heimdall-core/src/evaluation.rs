//! Evaluación de resultados etiquetados por humanos; no ejecuta agentes ni modelos.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub expected: bool,
    pub baseline: Option<bool>,
    pub heimdall: Option<bool>,
}
#[derive(Debug, Default, Serialize)]
pub struct Metrics {
    pub reviewed: usize,
    pub pending: usize,
    pub true_positive: usize,
    pub false_positive: usize,
    pub false_negative: usize,
    pub true_negative: usize,
    pub precision: Option<f64>,
    pub recall_reviewed: Option<f64>,
}
pub fn calculate(cases: &[Case], prediction: impl Fn(&Case) -> Option<bool>) -> Metrics {
    let mut m = Metrics::default();
    for case in cases {
        match (case.expected, prediction(case)) {
            (_, None) => m.pending += 1,
            (true, Some(true)) => {
                m.reviewed += 1;
                m.true_positive += 1
            }
            (false, Some(true)) => {
                m.reviewed += 1;
                m.false_positive += 1
            }
            (true, Some(false)) => {
                m.reviewed += 1;
                m.false_negative += 1
            }
            (false, Some(false)) => {
                m.reviewed += 1;
                m.true_negative += 1
            }
        }
    }
    let predicted = m.true_positive + m.false_positive;
    let positives = m.true_positive + m.false_negative;
    if predicted > 0 {
        m.precision = Some(m.true_positive as f64 / predicted as f64);
    }
    if positives > 0 {
        m.recall_reviewed = Some(m.true_positive as f64 / positives as f64);
    }
    m
}
