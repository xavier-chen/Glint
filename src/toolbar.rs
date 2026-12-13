use crate::Tool;
use serde::{Deserialize, Deserializer, Serializer};

// Names in the configuration are independent of localized labels and enum indices.
const BUTTONS: [(&str, Tool); 7] = [
    ("copy", Tool::Copy),
    ("paste", Tool::Paste),
    ("select-all", Tool::SelectAll),
    ("translate", Tool::Translate),
    ("open-link", Tool::Link),
    ("google", Tool::Google),
    ("more", Tool::More),
];

pub fn defaults() -> Vec<Tool> {
    BUTTONS.map(|(_, button)| button).into()
}

pub fn serialize<S: Serializer>(order: &[Tool], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(
        order
            .iter()
            .map(|button| BUTTONS.iter().find(|(_, tool)| tool == button).unwrap().0),
    )
}

pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Tool>, D::Error> {
    let saved = serde_json::Value::deserialize(deserializer)?;
    // Accept old or hand-edited orders while keeping each action exactly once.
    let mut order = Vec::with_capacity(BUTTONS.len());
    let ids = saved
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str());
    for id in ids.chain(BUTTONS.map(|(name, _)| name)) {
        if let Some(&(_, tool)) = BUTTONS.iter().find(|(name, _)| *name == id) {
            if !order.contains(&tool) {
                order.push(tool);
            }
        }
    }
    Ok(order)
}

pub fn reorder(order: &mut [Tool], from: usize, to: usize) -> bool {
    if from >= order.len() || to >= order.len() || from == to {
        return false;
    }
    if from < to {
        order[from..=to].rotate_left(1);
    } else {
        order[to..=from].rotate_right(1);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn migrations_keep_existing_preferences() {
        let old: Config = serde_json::from_str(r#"{"theme":2,"duration":0}"#).unwrap();
        assert_eq!(old.order, defaults());
        let edited: Config =
            serde_json::from_str(r#"{"theme":2,"order":["google","more","other","google",null]}"#)
                .unwrap();
        assert_eq!(edited.theme, 2);
        assert_eq!(
            edited.order,
            [
                Tool::Google,
                Tool::More,
                Tool::Copy,
                Tool::Paste,
                Tool::SelectAll,
                Tool::Translate,
                Tool::Link,
            ]
        );
    }

    #[test]
    fn all_moves_persist_and_preserve_other_positions() {
        for from in 0..BUTTONS.len() {
            for to in 0..BUTTONS.len() {
                let mut c = Config::default();
                let mut expected = defaults();
                let tool = expected.remove(from);
                expected.insert(to, tool);
                assert_eq!(reorder(&mut c.order, from, to), from != to);
                let saved = serde_json::to_vec(&c).unwrap();
                let loaded: Config = serde_json::from_slice(&saved).unwrap();
                assert_eq!(loaded.order, expected);
            }
        }
        assert!(!reorder(&mut defaults(), 0, BUTTONS.len()));
    }
}
