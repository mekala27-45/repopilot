//! Prevent the static reviewer from drifting away from the Rust planner.
use repopilot::{evaluate::sample_tasks, fixture::sample_index, plan::build_plan};

#[test]
fn review_examples_match_the_sample_plans() {
    let html = include_str!("../docs/index.html");
    let index = sample_index();
    let samples: Vec<&str> = html.split("\"issue\":\"").skip(1).collect();
    assert_eq!(samples.len(), 3);
    for (sample, task) in samples.iter().zip(sample_tasks()) {
        let plan = build_plan(&index, task.issue).unwrap();
        assert!(sample.starts_with(task.issue));
        assert_eq!(plan.selected_tests.len(), 1);
        let target = format!("\"test\":\"{}\"", plan.selected_tests[0]);
        assert!(sample.contains(target.as_str()), "wrong test for {}", task.issue);

        let mut remaining = *sample;
        for file in plan.ranked.iter().take(3) {
            let key = format!("[\"{}\",\"{:.2}\",", file.path, file.score);
            remaining = remaining
                .split_once(key.as_str())
                .unwrap_or_else(|| panic!("missing ranked entry {key} for {}", task.issue))
                .1;
        }
    }
}
