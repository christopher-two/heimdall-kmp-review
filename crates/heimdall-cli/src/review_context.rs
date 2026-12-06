//! Describes which paginated audit candidates are actually present in a package.
use serde_json::{json, Value};

pub(crate) fn coverage(unit: &Value) -> Value {
    let offset = unit["pagination"]["offset"].as_u64();
    let limit = unit["pagination"]["limit"].as_u64().filter(|n| *n > 0);
    json!({
        "signals": page(unit, "signals", "signals_total", offset, limit),
        "similar_candidates": page(unit, "similar_candidates", "similar_candidates_total", offset, limit),
        "same_name_candidates": page(unit, "same_name_candidates", "same_name_candidates_total", offset, limit),
        "expect_actual": page(unit, "expect_actual", "expect_actual_total", offset, limit)
    })
}

fn page(
    unit: &Value,
    field: &str,
    total_field: &str,
    offset: Option<u64>,
    limit: Option<u64>,
) -> Value {
    let count = unit[field].as_array().map(|items| items.len() as u64);
    let total = unit[total_field].as_u64();
    let (Some(offset), Some(limit), Some(count), Some(total)) = (offset, limit, count, total)
    else {
        return json!({"status":"desconocido","total":total,"returned":count});
    };
    if count != total.saturating_sub(offset).min(limit) {
        return json!({"status":"desconocido","total":total,"returned":count});
    }
    // Ranges are zero-based and half-open; clamp offsets beyond the end.
    let start = offset.min(total);
    let end = start + count;
    let mut missing = Vec::new();
    if start > 0 {
        missing.push(json!({"from":0,"to_exclusive":start}));
    }
    if end < total {
        missing.push(json!({"from":end,"to_exclusive":total}));
    }
    json!({"status":if missing.is_empty() {"completo"} else {"parcial"},"total":total,"returned":count,"range":{"from":start,"to_exclusive":end},"missing_ranges":missing})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_not_claim_completeness_for_inconsistent_pages() {
        let unit = json!({"signals": [1], "signals_total": 2});
        assert_eq!(
            page(&unit, "signals", "signals_total", Some(0), Some(2))["status"],
            "desconocido"
        );
        assert_eq!(
            page(&unit, "signals", "signals_total", Some(0), Some(1))["status"],
            "parcial"
        );
        let empty = json!({"signals": [], "signals_total": 0});
        assert_eq!(
            page(&empty, "signals", "signals_total", Some(4), Some(1))["status"],
            "completo"
        );
    }
}
