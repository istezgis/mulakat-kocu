//! Mentora giden isteklerin toplamları.

use coach_core::Coach;
use coach_core::store::Store;
use coach_core::usage::{MentorRequest, Tokens};

fn request(
    at: i64,
    provider: &str,
    work: &str,
    tokens: Option<(i64, i64, i64)>,
    failed: bool,
) -> MentorRequest {
    let tokens = tokens.map(|(input, cached, output)| Tokens { input, cached, output });
    MentorRequest { at, provider: provider.into(), work: work.into(), tokens, failed }
}

#[test]
fn requests_are_summed_by_period_mentor_and_work() {
    let coach = Coach::new(Store::in_memory().unwrap()).unwrap();
    assert_eq!(coach.usage(0, 0).unwrap().since, None);
    for one in [
        request(10, "claude", "case", Some((100, 5, 20)), false),
        request(50, "claude", "case", Some((1, 2, 3)), true),
        request(90, "claude", "case", None, true),
        request(90, "chatgpt", "talk", Some((7, 0, 1)), false),
    ] {
        coach.count_request(&one).unwrap();
    }
    let usage = coach.usage(90, 50).unwrap();
    assert_eq!(usage.since, Some(10));

    let case = |rows: &[coach_core::usage::UsageRow]| {
        let row = rows.iter().find(|row| row.work == "case").unwrap();
        ((row.requests, row.failed, row.uncounted), (row.input, row.cached, row.output))
    };
    // Bilinmeyen sayı sıfır gibi toplanır ama ayrıca bildirilir.
    assert_eq!(case(&usage.today), ((1, 1, 1), (0, 0, 0)));
    assert_eq!(case(&usage.week), ((2, 2, 1), (1, 2, 3)));
    assert_eq!(case(&usage.total), ((3, 2, 1), (101, 7, 23)));
    assert!(usage.today.iter().any(|row| (row.provider.as_str(), row.input) == ("chatgpt", 7)));
}
