use std::collections::{BTreeMap, BTreeSet};

use sany_core::File;

pub struct TreeRow {
    pub depth: usize,
    pub name: String,
    pub dir: Option<String>,
    pub open: bool,
    pub file: Option<usize>,
}

#[derive(Default)]
struct Node {
    dirs: BTreeMap<String, Node>,
    files: BTreeMap<String, usize>,
}

pub fn rows(files: &[File], collapsed: &BTreeSet<String>) -> Vec<TreeRow> {
    let mut root = Node::default();
    for (index, file) in files.iter().enumerate() {
        let mut node = &mut root;
        let mut parts = file.path.split('/').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_some() {
                node = node.dirs.entry(part.to_string()).or_default();
            } else {
                node.files.insert(part.to_string(), index);
            }
        }
    }
    let mut out = Vec::new();
    walk(&root, "", 0, collapsed, &mut out);
    out
}

fn walk(
    node: &Node,
    prefix: &str,
    depth: usize,
    collapsed: &BTreeSet<String>,
    out: &mut Vec<TreeRow>,
) {
    for (name, child) in &node.dirs {
        let mut label = name.clone();
        let mut path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let mut tip = child;
        while tip.files.is_empty() && tip.dirs.len() == 1 {
            let (next_name, next) = tip.dirs.iter().next().unwrap();
            label = format!("{label}/{next_name}");
            path = format!("{path}/{next_name}");
            tip = next;
        }
        let open = !collapsed.contains(&path);
        out.push(TreeRow {
            depth,
            name: label,
            dir: Some(path.clone()),
            open,
            file: None,
        });
        if open {
            walk(tip, &path, depth + 1, collapsed, out);
        }
    }
    for (name, index) in &node.files {
        out.push(TreeRow {
            depth,
            name: name.clone(),
            dir: None,
            open: false,
            file: Some(*index),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(paths: &[&str]) -> Vec<File> {
        paths
            .iter()
            .map(|p| File {
                path: p.to_string(),
                content: Vec::new(),
                executable: false,
            })
            .collect()
    }

    fn names(rows: &[TreeRow]) -> Vec<String> {
        rows.iter()
            .map(|r| format!("{}{}", "  ".repeat(r.depth), r.name))
            .collect()
    }

    #[test]
    fn folders_come_first_and_files_nest_under_them() {
        let list = files(&["b.txt", "src/a.rs", "src/z/m.rs", "a.txt"]);
        let rows = rows(&list, &BTreeSet::new());
        assert_eq!(
            names(&rows),
            ["src", "  z", "    m.rs", "  a.rs", "a.txt", "b.txt"]
        );
        assert_eq!(rows[3].file, Some(1));
        assert_eq!(rows[0].dir.as_deref(), Some("src"));
    }

    #[test]
    fn a_collapsed_folder_hides_what_is_inside() {
        let list = files(&["src/a.rs", "src/z/m.rs", "top.txt"]);
        let collapsed = BTreeSet::from(["src".to_string()]);
        let rows = rows(&list, &collapsed);
        assert_eq!(names(&rows), ["src", "top.txt"]);
        assert!(!rows[0].open);
    }

    #[test]
    fn a_chain_of_single_folders_is_one_row() {
        let list = files(&["src/main/java/App.java", "src/main/java/Util.java"]);
        let rows = rows(&list, &BTreeSet::new());
        assert_eq!(names(&rows), ["src/main/java", "  App.java", "  Util.java"]);
        assert_eq!(rows[0].dir.as_deref(), Some("src/main/java"));
        let collapsed = BTreeSet::from(["src/main/java".to_string()]);
        assert_eq!(names(&super::rows(&list, &collapsed)), ["src/main/java"]);
    }

    #[test]
    fn a_folder_with_a_file_is_not_merged_with_its_child() {
        let list = files(&["src/lib.rs", "src/deep/x.rs"]);
        let rows = rows(&list, &BTreeSet::new());
        assert_eq!(names(&rows), ["src", "  deep", "    x.rs", "  lib.rs"]);
    }

    #[test]
    fn no_files_give_no_rows() {
        assert!(rows(&[], &BTreeSet::new()).is_empty());
    }
}
