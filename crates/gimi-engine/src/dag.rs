use gimi_core::{GimiError, Pipeline, Result};
use petgraph::algo::toposort;
use petgraph::graph::{DiGraph, NodeIndex};
use std::collections::HashMap;

/// Build a directed acyclic graph from pipeline stage dependencies.
///
/// Edges flow from dependency → dependent (i.e., `build → docker` means
/// "build must run before docker"). Both `depends_on` and `parallel_with`
/// are resolved: `parallel_with: X` copies X's dependencies to the current stage.
pub fn build_dag(pipeline: &Pipeline) -> Result<DiGraph<String, ()>> {
    let mut graph = DiGraph::new();
    let mut name_to_idx: HashMap<&str, NodeIndex> = HashMap::new();

    // Add all stage nodes first
    for stage in &pipeline.stages {
        let idx = graph.add_node(stage.name.clone());
        name_to_idx.insert(&stage.name, idx);
    }

    let available = pipeline
        .stages
        .iter()
        .map(|s| s.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");

    // Add dependency edges
    for stage in &pipeline.stages {
        let stage_idx = name_to_idx[stage.name.as_str()];

        for dep in &stage.depends_on {
            let dep_idx = *name_to_idx.get(dep.as_str()).ok_or_else(|| {
                GimiError::MissingDependency {
                    stage: stage.name.clone(),
                    dependency: dep.clone(),
                    available: available.clone(),
                }
            })?;
            graph.add_edge(dep_idx, stage_idx, ());
        }

        // parallel_with: share the same dependencies as the target stage
        if let Some(ref parallel) = stage.parallel_with {
            let parallel_idx =
                *name_to_idx.get(parallel.as_str()).ok_or_else(|| {
                    GimiError::MissingDependency {
                        stage: stage.name.clone(),
                        dependency: parallel.clone(),
                        available: available.clone(),
                    }
                })?;

            // Copy all incoming edges from the parallel stage to this stage
            let incoming: Vec<NodeIndex> = graph
                .neighbors_directed(parallel_idx, petgraph::Direction::Incoming)
                .collect();
            for dep_idx in incoming {
                graph.add_edge(dep_idx, stage_idx, ());
            }
        }
    }

    // Verify acyclicity
    toposort(&graph, None).map_err(|_| GimiError::CyclicDependency)?;

    Ok(graph)
}

/// Compute parallel execution batches via topological sort.
///
/// Returns groups of stage names. Stages within the same batch have no
/// mutual dependencies and can be executed concurrently.
pub fn execution_order(graph: &DiGraph<String, ()>) -> Result<Vec<Vec<String>>> {
    // Kahn's algorithm for level-based topological sort
    let node_count = graph.node_count();
    if node_count == 0 {
        return Ok(vec![]);
    }

    let mut in_degree: HashMap<NodeIndex, usize> = HashMap::new();
    for idx in graph.node_indices() {
        in_degree.insert(
            idx,
            graph
                .neighbors_directed(idx, petgraph::Direction::Incoming)
                .count(),
        );
    }

    let mut batches: Vec<Vec<String>> = Vec::new();
    let mut remaining = node_count;

    while remaining > 0 {
        let batch: Vec<NodeIndex> = in_degree
            .iter()
            .filter(|(_, &deg)| deg == 0)
            .map(|(&idx, _)| idx)
            .collect();

        if batch.is_empty() {
            return Err(GimiError::CyclicDependency);
        }

        let mut batch_names: Vec<String> = batch
            .iter()
            .map(|&idx| graph[idx].clone())
            .collect();
        batch_names.sort(); // Deterministic ordering within a batch

        for &idx in &batch {
            in_degree.remove(&idx);
            for neighbor in graph.neighbors(idx) {
                if let Some(deg) = in_degree.get_mut(&neighbor) {
                    *deg -= 1;
                }
            }
        }

        remaining -= batch.len();
        batches.push(batch_names);
    }

    Ok(batches)
}

/// Resolve execution order for a specific stage including its transitive dependencies.
pub fn resolve_stage_with_deps(
    graph: &DiGraph<String, ()>,
    stage: &str,
) -> Result<Vec<Vec<String>>> {
    // Find the target node
    let target_idx = graph
        .node_indices()
        .find(|&idx| graph[idx] == stage)
        .ok_or_else(|| {
            let available = graph
                .node_indices()
                .map(|idx| graph[idx].as_str())
                .collect::<Vec<_>>()
                .join(", ");
            GimiError::StageNotFound {
                name: stage.to_string(),
                available,
            }
        })?;

    // BFS backwards to find all transitive dependencies
    let mut required: std::collections::HashSet<NodeIndex> = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::new();
    required.insert(target_idx);
    queue.push_back(target_idx);

    while let Some(node) = queue.pop_front() {
        for dep in graph.neighbors_directed(node, petgraph::Direction::Incoming) {
            if required.insert(dep) {
                queue.push_back(dep);
            }
        }
    }

    // Build sub-graph execution order
    let full_order = execution_order(graph)?;
    let filtered: Vec<Vec<String>> = full_order
        .into_iter()
        .map(|batch| {
            batch
                .into_iter()
                .filter(|name| {
                    graph
                        .node_indices()
                        .any(|idx| graph[idx] == *name && required.contains(&idx))
                })
                .collect::<Vec<_>>()
        })
        .filter(|batch| !batch.is_empty())
        .collect();

    Ok(filtered)
}

/// Render the DAG as ASCII art for terminal display.
pub fn render_ascii(graph: &DiGraph<String, ()>) -> Result<String> {
    let batches = execution_order(graph)?;
    let mut lines = Vec::new();

    for (i, batch) in batches.iter().enumerate() {
        if i > 0 {
            // Draw arrows from previous batch
            let arrow_count = batch.len().max(1);
            let arrows = (0..arrow_count).map(|_| "  │").collect::<Vec<_>>().join("  ");
            lines.push(arrows);
            let arrows = (0..arrow_count).map(|_| "  ▼").collect::<Vec<_>>().join("  ");
            lines.push(arrows);
        }

        let stage_boxes: Vec<String> = batch
            .iter()
            .map(|name| format!("[{}]", name))
            .collect();

        if batch.len() > 1 {
            lines.push(format!("  {} (parallel)", stage_boxes.join("  ")));
        } else {
            lines.push(format!("  {}", stage_boxes.join("  ")));
        }
    }

    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_pipeline;

    #[test]
    fn linear_pipeline_produces_sequential_batches() {
        let yaml = r#"
version: "1"
name: test
stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: echo build
  - name: test
    depends_on: [build]
    steps:
      - name: test
        type: shell
        run: echo test
  - name: deploy
    depends_on: [test]
    steps:
      - name: deploy
        type: shell
        run: echo deploy
"#;
        let pipeline = parse_pipeline(yaml).unwrap();
        let graph = build_dag(&pipeline).unwrap();
        let batches = execution_order(&graph).unwrap();
        assert_eq!(batches.len(), 3);
        assert_eq!(batches[0], vec!["build"]);
        assert_eq!(batches[1], vec!["test"]);
        assert_eq!(batches[2], vec!["deploy"]);
    }

    #[test]
    fn parallel_stages_share_batch() {
        let yaml = r#"
version: "1"
name: test
stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: echo build
  - name: check
    parallel_with: build
    steps:
      - name: lint
        type: shell
        run: echo lint
  - name: deploy
    depends_on: [build, check]
    steps:
      - name: deploy
        type: shell
        run: echo deploy
"#;
        let pipeline = parse_pipeline(yaml).unwrap();
        let graph = build_dag(&pipeline).unwrap();
        let batches = execution_order(&graph).unwrap();
        assert_eq!(batches.len(), 2);
        assert!(batches[0].contains(&"build".to_string()));
        assert!(batches[0].contains(&"check".to_string()));
        assert_eq!(batches[1], vec!["deploy"]);
    }

    #[test]
    fn resolve_stage_deps() {
        let yaml = r#"
version: "1"
name: test
stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: echo build
  - name: test
    depends_on: [build]
    steps:
      - name: test
        type: shell
        run: echo test
  - name: deploy
    depends_on: [test]
    steps:
      - name: deploy
        type: shell
        run: echo deploy
  - name: notify
    depends_on: [deploy]
    steps:
      - name: notify
        type: shell
        run: echo notify
"#;
        let pipeline = parse_pipeline(yaml).unwrap();
        let graph = build_dag(&pipeline).unwrap();
        let batches = resolve_stage_with_deps(&graph, "deploy").unwrap();
        assert_eq!(batches.len(), 3);
        // Should include build, test, deploy but not notify
        let all_stages: Vec<&str> = batches.iter().flatten().map(|s| s.as_str()).collect();
        assert!(all_stages.contains(&"build"));
        assert!(all_stages.contains(&"test"));
        assert!(all_stages.contains(&"deploy"));
        assert!(!all_stages.contains(&"notify"));
    }
}
