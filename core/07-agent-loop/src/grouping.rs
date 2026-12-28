//! CHAT_TOOL_CALL_GROUPING, David's first customization
//! rule: consecutive calls of the same tool fold into one
//! box in the chat view instead of one box per call. The
//! session keeps the flat list of call names; this module
//! folds it for the finished report.

/// One resolved tool call, as the grouping sees it: just
/// its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallRef {
    /// The tool's name.
    pub name: String,
}

/// One folded group: a tool name and how many consecutive
/// calls it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The tool's name.
    pub name: String,
    /// How many consecutive calls folded into this group.
    pub count: u32,
}

impl Group {
    /// Render one group as JSON: {"name": ..., "count": n}.
    pub fn to_json(&self) -> String {
        serde_json::json!({ "name": self.name, "count": self.count }).to_string()
    }
}

/// Fold a run of tool call names into groups. When
/// `enabled` is true, consecutive equal names fold into
/// one group with a count; when false, every call is its
/// own group of one.
pub fn group_consecutive(names: &[String], enabled: bool) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for name in names {
        if enabled {
            if let Some(last) = groups.last_mut() {
                if last.name == *name {
                    last.count += 1;
                    continue;
                }
            }
        }
        groups.push(Group {
            name: name.clone(),
            count: 1,
        });
    }
    groups
}

/// The groups as a JSON array value, for embedding in the
/// finished action.
pub fn groups_json(groups: &[Group]) -> serde_json::Value {
    serde_json::Value::Array(
        groups
            .iter()
            .map(|g| serde_json::json!({ "name": g.name, "count": g.count }))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn consecutive_equal_names_fold_when_enabled() {
        let g = group_consecutive(&names(&["read", "read", "write", "read"]), true);
        assert_eq!(g.len(), 3);
        assert_eq!((g[0].name.as_str(), g[0].count), ("read", 2));
        assert_eq!((g[1].name.as_str(), g[1].count), ("write", 1));
        assert_eq!((g[2].name.as_str(), g[2].count), ("read", 1));
    }

    #[test]
    fn every_call_is_its_own_group_when_disabled() {
        let g = group_consecutive(&names(&["read", "read"]), false);
        assert_eq!(g.len(), 2);
        assert!(g.iter().all(|x| x.count == 1));
    }

    #[test]
    fn group_json_shape() {
        let g = Group {
            name: "read".to_owned(),
            count: 3,
        };
        let v: serde_json::Value = serde_json::from_str(&g.to_json()).unwrap();
        assert_eq!(v["name"], "read");
        assert_eq!(v["count"], 3);
        assert_eq!(group_consecutive(&[], true).len(), 0);
    }
}
