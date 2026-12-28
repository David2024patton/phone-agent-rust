//! The folder-hub memory graph (NG26), a port of the
//! original's `MemoryGraph`: one hub per folder, every
//! memory tied to its hub, and memories tied to each
//! other when they talk about the same things.
//!
//! Hubs key by folder, the original's shape: a custom
//! folder is "f:Name" and a built-in category folder is
//! "c:CATEGORY". The branch that first built this graph
//! keyed hubs by kind ("c:KIND") because the store had
//! no folders yet; when NG24 (organisation) and NG25
//! (sections) landed ahead of this release, the hub
//! source and the keyword link reason took over at the
//! landing, with no wire change: [`LinkWhy`] already
//! carried the keyword word, and a memory with no
//! custom folder and the FACT category still keys
//! "c:FACT", exactly as the kind shape read.
//!
//! Pure data in, pure data out: the builder takes the
//! live memories (the store list, folded originals
//! already excluded) and the named caps, and hands back
//! hubs, nodes, and links the memory surface can draw
//! or list. No store access, no clock, nothing logged:
//! the counts the caller logs come from the result.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::model::{
    ConsolidationCaps, GraphHub, GraphLink, GraphNode, LinkWhy, Memory, MemoryGraph,
};

/// Words that say nothing about what a memory is about,
/// carried over from the original's stop list.
const STOP_WORDS: &[&str] = &[
    "about", "after", "again", "also", "always", "because", "been", "before", "being", "could",
    "does", "doing", "each", "every", "from", "have", "having", "into", "just", "like", "made",
    "make", "more", "most", "much", "must", "never", "only", "other", "over", "same", "should",
    "some", "such", "than", "that", "their", "them", "then", "there", "these", "they", "thing",
    "things", "this", "those", "through", "uses", "using", "very", "want", "wants", "were", "what",
    "when", "where", "which", "while", "will", "with", "would", "your", "user", "users", "prefers",
    "prefer",
];

/// The hub key for one memory, the original's folder
/// shape: "f:" plus the custom folder name when the
/// memory sits in one, otherwise "c:" plus its category
/// (the built-in folder the category names).
pub fn hub_key(memory: &Memory) -> String {
    match &memory.org.folder {
        Some(name) => format!("f:{name}"),
        None => format!(
            "c:{}",
            crate::org::category_from_stored(&memory.org.category)
        ),
    }
}

/// The topic words of a text: lowercase alphanumeric
/// words of at least four characters, minus the stop
/// list and pure numbers, with a trailing plural "s"
/// folded off long words. The original's `words`.
pub fn topic_words(text: &str) -> HashSet<String> {
    let stop: HashSet<&str> = STOP_WORDS.iter().copied().collect();
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 4)
        .filter(|w| !stop.contains(w))
        .filter(|w| !w.chars().all(|c| c.is_ascii_digit()))
        .map(|w| {
            if w.chars().count() > 5 && w.ends_with('s') {
                w[..w.len() - 1].to_string()
            } else {
                w.to_string()
            }
        })
        .collect()
}

/// Build the graph over `memories` (live only, in the
/// order the nodes should come back; the store list's
/// newest-first order is what the surface passes).
pub fn build_graph(memories: &[Memory], caps: &ConsolidationCaps) -> MemoryGraph {
    // Hub order: the FACT built-in first (the default
    // folder most memories sit in), then the other
    // built-in categories in their named order, then
    // custom folders and anything else in the order
    // they first appear.
    let mut hub_keys: Vec<String> = Vec::new();
    for wanted in [
        "c:FACT",
        "c:PROFILE",
        "c:PREFERENCE",
        "c:PROJECT",
        "c:DECISION",
    ] {
        if memories.iter().any(|m| hub_key(m) == wanted) {
            hub_keys.push(wanted.to_string());
        }
    }
    for m in memories {
        let key = hub_key(m);
        if !hub_keys.contains(&key) {
            hub_keys.push(key);
        }
    }
    let hub_index: HashMap<&str, usize> = hub_keys
        .iter()
        .enumerate()
        .map(|(i, key)| (key.as_str(), i))
        .collect();
    let hubs: Vec<GraphHub> = hub_keys
        .iter()
        .map(|key| GraphHub {
            key: key.clone(),
            size: memories.iter().filter(|m| &hub_key(m) == key).count() as u64,
        })
        .collect();
    let nodes: Vec<GraphNode> = memories
        .iter()
        .map(|m| GraphNode {
            memory_id: m.id,
            hub: hub_index[hub_key(m).as_str()],
        })
        .collect();
    MemoryGraph {
        hubs,
        nodes,
        links: build_links(memories, caps),
    }
}

/// Score the links. Only pairs sharing at least one
/// topic word are scored, through an index of which
/// memories use each word, so a few thousand memories
/// stay quick. A word used by most memories says
/// nothing about a pair and is skipped. Pairs that
/// share a trigger keyword (NG24's keywords column)
/// earn the original's keyword bonus of 0.45 on top of
/// their topic strength, and the link's reason becomes
/// [`LinkWhy::Keyword`]; a shared keyword alone is
/// enough to link, at the bonus strength.
fn build_links(memories: &[Memory], caps: &ConsolidationCaps) -> Vec<GraphLink> {
    if memories.len() < 2 {
        return Vec::new();
    }
    let topics: Vec<HashSet<String>> = memories.iter().map(|m| topic_words(&m.text)).collect();
    let common = ((memories.len() as f64 * caps.graph_common_word_fraction) as usize)
        .max(caps.graph_common_word_floor as usize);
    let mut index: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, set) in topics.iter().enumerate() {
        for word in set {
            index.entry(word.as_str()).or_default().push(i);
        }
    }
    let mut best: BTreeMap<(usize, usize), GraphLink> = BTreeMap::new();
    for i in 0..memories.len() {
        let mut shared: HashMap<usize, usize> = HashMap::new();
        for word in &topics[i] {
            if let Some(users) = index.get(word.as_str()) {
                if users.len() <= common {
                    for &j in users {
                        if j != i {
                            *shared.entry(j).or_insert(0) += 1;
                        }
                    }
                }
            }
        }
        let mut scored: Vec<(usize, f64)> = shared
            .iter()
            .map(|(&j, &overlap)| {
                let union = (topics[i].len() + topics[j].len() - overlap).max(1);
                (j, overlap as f64 / union as f64)
            })
            .filter(|(_, strength)| *strength >= caps.graph_min_strength)
            .collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored.truncate(caps.graph_max_links_per_node as usize);
        for (j, strength) in scored {
            let (a, b) = if i < j { (i, j) } else { (j, i) };
            let entry = best.entry((a, b)).or_insert(GraphLink {
                a,
                b,
                strength,
                why: LinkWhy::Topic,
            });
            if entry.strength < strength {
                entry.strength = strength;
            }
        }
    }
    // The keyword pass: pairs sharing a trigger keyword
    // gain the 0.45 bonus over their topic strength
    // (zero when they share no topic word), capped at
    // 1.0, and the reason becomes Keyword. The bonus
    // alone clears the minimum strength, so a shared
    // keyword links a pair even with no topic overlap.
    let keyword_sets: Vec<HashSet<String>> = memories
        .iter()
        .map(|m| {
            crate::org::parse_keywords(&m.org.keywords)
                .into_iter()
                .collect()
        })
        .collect();
    for i in 0..memories.len() {
        for j in (i + 1)..memories.len() {
            if keyword_sets[i].is_disjoint(&keyword_sets[j]) {
                continue;
            }
            let topic_strength = best.get(&(i, j)).map(|l| l.strength).unwrap_or(0.0);
            let strength = (topic_strength + 0.45).min(1.0);
            let entry = best.entry((i, j)).or_insert(GraphLink {
                a: i,
                b: j,
                strength,
                why: LinkWhy::Keyword,
            });
            if entry.strength < strength {
                entry.strength = strength;
            }
            entry.why = LinkWhy::Keyword;
        }
    }
    best.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps() -> ConsolidationCaps {
        ConsolidationCaps {
            min_cluster: 3,
            max_digest_chars: 20_000,
            fact_heading: "Facts".to_string(),
            experience_heading: "Experiences".to_string(),
            graph_max_links_per_node: 3,
            graph_min_strength: 0.14,
            graph_common_word_fraction: 0.25,
            graph_common_word_floor: 8,
        }
    }

    fn memory(id: u64, kind: &str, text: &str) -> Memory {
        Memory {
            id,
            kind: kind.to_string(),
            text: text.to_string(),
            source_chat: "c".to_string(),
            source_kind: "typed".to_string(),
            created_unix: 100 + id as i64,
            updated_unix: 100 + id as i64,
            org: crate::org::Organisation::default(),
            section: "SHARED".to_string(),
            agent_id: None,
            is_summary: false,
            consolidated_into: None,
            last_used_unix: 0,
            use_count: 0,
            project: String::new(),
            speaker_pro_id: String::new(),
        }
    }

    #[test]
    fn words_fold_plurals_and_drop_stop_words() {
        let words = topic_words("David keeps bees and the bees make honey");
        assert!(words.contains("david"));
        assert!(words.contains("keeps"));
        assert!(words.contains("honey"));
        assert!(!words.contains("make"));
        assert!(!words.contains("and"));
    }

    #[test]
    fn hubs_group_by_folder_and_links_join_related() {
        let mut project = memory(3, "experience", "the truck battery died at the depot");
        project.org.category = "PROJECT".to_string();
        let memories = vec![
            memory(1, "fact", "the bees need sugar water in winter"),
            memory(2, "fact", "sugar water feeds the bees through winter"),
            project,
        ];
        let graph = build_graph(&memories, &caps());
        assert_eq!(graph.hubs.len(), 2);
        assert_eq!(graph.hubs[0].key, "c:FACT");
        assert_eq!(graph.hubs[0].size, 2);
        assert_eq!(graph.hubs[1].key, "c:PROJECT");
        assert_eq!(graph.nodes.len(), 3);
        assert_eq!(graph.nodes[0].hub, 0);
        assert_eq!(graph.nodes[2].hub, 1);
        assert_eq!(graph.links.len(), 1);
        let link = &graph.links[0];
        assert_eq!((link.a, link.b), (0, 1));
        assert_eq!(link.why, LinkWhy::Topic);
        assert!(link.strength >= 0.14);
        assert_eq!(graph.neighbours(0), vec![1]);
        assert_eq!(graph.neighbours(2), Vec::<usize>::new());
    }

    #[test]
    fn custom_folder_memories_sit_in_their_own_hub() {
        let mut apiary = memory(1, "fact", "the bees need sugar water in winter");
        apiary.org.folder = Some("Apiary".to_string());
        let memories = vec![apiary, memory(2, "fact", "coffee beans roast dark")];
        let graph = build_graph(&memories, &caps());
        assert_eq!(graph.hubs.len(), 2);
        assert_eq!(graph.hubs[0].key, "c:FACT");
        assert_eq!(graph.hubs[1].key, "f:Apiary");
        assert_eq!(graph.nodes[0].hub, 1);
        assert_eq!(graph.nodes[1].hub, 0);
    }

    #[test]
    fn shared_keyword_links_with_the_bonus() {
        let mut a = memory(1, "fact", "coffee beans roast dark");
        a.org.keywords = "morning".to_string();
        let mut b = memory(2, "fact", "purple paint covers fences");
        b.org.keywords = "morning".to_string();
        let memories = vec![a, b];
        let graph = build_graph(&memories, &caps());
        assert_eq!(graph.links.len(), 1);
        let link = &graph.links[0];
        assert_eq!(link.why, LinkWhy::Keyword);
        assert!((link.strength - 0.45).abs() < 1e-9);
    }

    #[test]
    fn unrelated_memories_get_no_links() {
        let memories = vec![
            memory(1, "fact", "coffee beans roast dark"),
            memory(2, "fact", "purple paint covers fences"),
        ];
        let graph = build_graph(&memories, &caps());
        assert!(graph.links.is_empty());
    }

    #[test]
    fn empty_and_single_stores_have_no_links() {
        assert!(build_graph(&[], &caps()).links.is_empty());
        let one = vec![memory(1, "fact", "coffee beans roast dark")];
        let graph = build_graph(&one, &caps());
        assert_eq!(graph.hubs.len(), 1);
        assert!(graph.links.is_empty());
    }
}
